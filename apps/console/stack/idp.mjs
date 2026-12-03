import { createHash, createSign, generateKeyPairSync, randomBytes, randomUUID, sign, timingSafeEqual } from "node:crypto";
import { createServer } from "node:http";
import { inflateRawSync } from "node:zlib";

const PORT = Number(process.env.PORT ?? 8091);
const ISSUER = process.env.ISSUER ?? `http://localhost:${PORT}`;
const CLIENT_ID = process.env.CLIENT_ID ?? "kaeso-console";
const CLIENT_SECRET = process.env.CLIENT_SECRET ?? "idp-client-secret";
const KEY_ID = "mock";

const { privateKey, publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
const grants = new Map();

const base64url = (value) => Buffer.from(value).toString("base64url");
const escape = (value) => String(value).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

function same(a, b) {
  const left = Buffer.from(a);
  const right = Buffer.from(b);
  return left.length === right.length && timingSafeEqual(left, right);
}

function idToken(grant) {
  const issuedAt = Math.floor(Date.now() / 1000);
  const header = base64url(JSON.stringify({ alg: "RS256", typ: "JWT", kid: KEY_ID }));
  const claims = base64url(
    JSON.stringify({
      iss: ISSUER,
      sub: `sub-${createHash("sha256").update(grant.email).digest("hex").slice(0, 24)}`,
      aud: CLIENT_ID,
      iat: issuedAt,
      exp: issuedAt + 300,
      nonce: grant.nonce,
      auth_time: grant.authTime,
      email: grant.email,
      email_verified: true,
      name: grant.name,
    }),
  );
  const signature = createSign("RSA-SHA256").update(`${header}.${claims}`).sign(privateKey).toString("base64url");
  return `${header}.${claims}.${signature}`;
}

function send(res, status, body, headers = {}) {
  const json = typeof body !== "string";
  res.writeHead(status, { "content-type": json ? "application/json" : "text/html; charset=utf-8", "cache-control": "no-store", ...headers });
  res.end(json ? JSON.stringify(body) : body);
}

function discovery() {
  return {
    issuer: ISSUER,
    authorization_endpoint: `${ISSUER}/authorize`,
    token_endpoint: `${ISSUER}/token`,
    jwks_uri: `${ISSUER}/jwks`,
    response_types_supported: ["code"],
    subject_types_supported: ["public"],
    id_token_signing_alg_values_supported: ["RS256"],
    scopes_supported: ["openid", "email", "profile"],
    token_endpoint_auth_methods_supported: ["client_secret_basic", "client_secret_post"],
    claims_supported: ["sub", "email", "email_verified", "name"],
    code_challenge_methods_supported: ["S256"],
  };
}

function signInPage(params) {
  const hidden = [...params].map(([name, value]) => `<input type="hidden" name="${escape(name)}" value="${escape(value)}">`).join("");
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Mock identity provider</title></head><body><main><h1>Mock identity provider</h1><form method="post" action="/authorize">${hidden}<label>Email <input name="login_email" type="email" required></label><label>Name <input name="login_name" required></label><button type="submit">Sign in</button></form></main></body></html>`;
}

function authorize(form) {
  if (form.get("client_id") !== CLIENT_ID) return { error: "unknown client_id" };
  if (form.get("response_type") !== "code") return { error: "response_type must be code" };
  if (form.get("code_challenge_method") !== "S256" || !form.get("code_challenge")) return { error: "PKCE with S256 is required" };
  let redirect;
  try {
    redirect = new URL(form.get("redirect_uri") ?? "");
  } catch {
    return { error: "redirect_uri is missing" };
  }
  const code = base64url(randomBytes(24));
  grants.set(code, {
    nonce: form.get("nonce") ?? "",
    challenge: form.get("code_challenge"),
    redirect: redirect.href,
    email: form.get("login_email") ?? "",
    name: form.get("login_name") ?? "",
    authTime: Math.floor(Date.now() / 1000),
  });
  redirect.searchParams.set("code", code);
  redirect.searchParams.set("state", form.get("state") ?? "");
  return { location: redirect.href };
}

function clientOf(req, form) {
  const basic = /^Basic (.+)$/.exec(req.headers.authorization ?? "")?.[1];
  if (basic) {
    const [id, secret] = Buffer.from(basic, "base64").toString("utf8").split(":").map(decodeURIComponent);
    return { id, secret };
  }
  return { id: form.get("client_id"), secret: form.get("client_secret") };
}

function token(req, form) {
  const client = clientOf(req, form);
  if (client.id !== CLIENT_ID || !same(client.secret ?? "", CLIENT_SECRET)) return [401, { error: "invalid_client" }];
  if (form.get("grant_type") !== "authorization_code") return [400, { error: "unsupported_grant_type" }];
  const code = form.get("code") ?? "";
  const grant = grants.get(code);
  grants.delete(code);
  if (!grant || grant.redirect !== form.get("redirect_uri")) return [400, { error: "invalid_grant" }];
  const challenge = createHash("sha256")
    .update(form.get("code_verifier") ?? "")
    .digest("base64url");
  if (!same(challenge, grant.challenge)) return [400, { error: "invalid_grant", error_description: "PKCE verification failed" }];
  return [200, { access_token: base64url(randomBytes(24)), token_type: "Bearer", expires_in: 300, id_token: idToken(grant) }];
}

// SAML 2.0: metadata, an HTTP-Redirect sign-in page and an HTTP-POST answer with a signed assertion.
// The assertion and SignedInfo are written in their exclusive canonical form (XML-C14N 1.0 §2.3,
// exc-c14n §3), so their bytes are what gets digested and signed without an XML library.
const SAML = {
  entityId: `${ISSUER}/saml/metadata`,
  sso: `${ISSUER}/saml/sso`,
  assertion: "urn:oasis:names:tc:SAML:2.0:assertion",
  protocol: "urn:oasis:names:tc:SAML:2.0:protocol",
  metadata: "urn:oasis:names:tc:SAML:2.0:metadata",
  dsig: "http://www.w3.org/2000/09/xmldsig#",
  excC14n: "http://www.w3.org/2001/10/xml-exc-c14n#",
  email: "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress",
};

const der = {
  length(n) {
    if (n < 0x80) return Buffer.from([n]);
    const bytes = [];
    for (let v = n; v > 0; v = Math.floor(v / 256)) bytes.unshift(v % 256);
    return Buffer.from([0x80 | bytes.length, ...bytes]);
  },
  tlv: (tag, body) => Buffer.concat([Buffer.from([tag]), der.length(body.length), body]),
  seq: (...items) => der.tlv(0x30, Buffer.concat(items)),
  set: (...items) => der.tlv(0x31, Buffer.concat(items)),
  int: (bytes) => der.tlv(0x02, bytes[0] & 0x80 ? Buffer.concat([Buffer.from([0]), bytes]) : bytes),
  oid(dotted) {
    const [a, b, ...rest] = dotted.split(".").map(Number);
    const out = [40 * a + b];
    for (const n of rest) {
      const septets = [n % 128];
      for (let v = Math.floor(n / 128); v > 0; v = Math.floor(v / 128)) septets.unshift(0x80 | (v % 128));
      out.push(...septets);
    }
    return der.tlv(0x06, Buffer.from(out));
  },
  utf8: (text) => der.tlv(0x0c, Buffer.from(text)),
  time: (date) => der.tlv(0x17, Buffer.from(`${date.toISOString().replace(/[-:T]/g, "").slice(2, 14)}Z`)),
  bits: (bytes) => der.tlv(0x03, Buffer.concat([Buffer.from([0]), bytes])),
  explicit: (n, body) => der.tlv(0xa0 + n, body),
  null: () => Buffer.from([0x05, 0x00]),
};

const samlKeys = generateKeyPairSync("rsa", { modulusLength: 2048 });

function samlCertificate() {
  const day = 24 * 3600 * 1000;
  const rsaSha256 = der.seq(der.oid("1.2.840.113549.1.1.11"), der.null());
  const subject = der.seq(der.set(der.seq(der.oid("2.5.4.3"), der.utf8("Mock SAML identity provider"))));
  const tbs = der.seq(
    der.explicit(0, der.int(Buffer.from([2]))),
    der.int(Buffer.concat([Buffer.from([1]), randomBytes(8)])),
    rsaSha256,
    subject,
    der.seq(der.time(new Date(Date.now() - day)), der.time(new Date(Date.now() + 365 * day))),
    subject,
    samlKeys.publicKey.export({ type: "spki", format: "der" }),
  );
  return der.seq(tbs, rsaSha256, der.bits(sign("sha256", tbs, samlKeys.privateKey))).toString("base64");
}

const SAML_CERTIFICATE = samlCertificate();

// Canonical escaping: text escapes & < > and CR; attribute values escape & < " and TAB, LF, CR.
const text = (value) => String(value).replace(/[&<>\r]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\r": "&#xD;" })[c]);
const attr = (value) =>
  String(value).replace(/[&<"\t\n\r]/g, (c) => ({ "&": "&amp;", "<": "&lt;", '"': "&quot;", "\t": "&#x9;", "\n": "&#xA;", "\r": "&#xD;" })[c]);
const instant = (date) => date.toISOString().replace(/\.\d{3}Z$/, "Z");

function samlMetadata() {
  return `<?xml version="1.0" encoding="UTF-8"?><md:EntityDescriptor xmlns:md="${SAML.metadata}" entityID="${attr(SAML.entityId)}"><md:IDPSSODescriptor protocolSupportEnumeration="${SAML.protocol}"><md:KeyDescriptor use="signing"><ds:KeyInfo xmlns:ds="${SAML.dsig}"><ds:X509Data><ds:X509Certificate>${SAML_CERTIFICATE}</ds:X509Certificate></ds:X509Data></ds:KeyInfo></md:KeyDescriptor><md:NameIDFormat>${SAML.email}</md:NameIDFormat><md:SingleSignOnService Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect" Location="${attr(SAML.sso)}"/></md:IDPSSODescriptor></md:EntityDescriptor>`;
}

// A mistake in what the caller sent. Only these messages go back to the caller; any other error answers a bare 500.
class BadRequest extends Error {}

function samlRequest(params) {
  let xml;
  try {
    xml = inflateRawSync(Buffer.from(params.get("SAMLRequest") ?? "", "base64")).toString("utf8");
  } catch {
    throw new BadRequest("SAMLRequest is not a deflated, base64-encoded AuthnRequest");
  }
  const value = (name) =>
    new RegExp(` ${name}="([^"]*)"`)
      .exec(xml)?.[1]
      ?.replace(/&quot;/g, '"')
      .replace(/&lt;/g, "<")
      .replace(/&gt;/g, ">")
      .replace(/&amp;/g, "&");
  const audience = /<saml:Issuer>([^<]*)<\/saml:Issuer>/.exec(xml)?.[1]?.replace(/&amp;/g, "&");
  const id = value("ID");
  const acs = value("AssertionConsumerServiceURL");
  if (!id || !acs || !audience) throw new BadRequest("not an AuthnRequest");
  return { id, acs, audience, forceAuthn: value("ForceAuthn") === "true" };
}

function signedAssertion({ id, request, acs, audience, email, name, now }) {
  const until = new Date(now.getTime() + 5 * 60 * 1000);
  const issuer = `<saml:Issuer>${text(SAML.entityId)}</saml:Issuer>`;
  const rest =
    `<saml:Subject><saml:NameID Format="${SAML.email}">${text(email)}</saml:NameID>` +
    `<saml:SubjectConfirmation Method="urn:oasis:names:tc:SAML:2.0:cm:bearer"><saml:SubjectConfirmationData${request ? ` InResponseTo="${attr(request)}"` : ""} NotOnOrAfter="${instant(until)}" Recipient="${attr(acs)}"></saml:SubjectConfirmationData></saml:SubjectConfirmation></saml:Subject>` +
    `<saml:Conditions NotBefore="${instant(now)}" NotOnOrAfter="${instant(until)}"><saml:AudienceRestriction><saml:Audience>${text(audience)}</saml:Audience></saml:AudienceRestriction></saml:Conditions>` +
    `<saml:AuthnStatement AuthnInstant="${instant(now)}"><saml:AuthnContext><saml:AuthnContextClassRef>urn:oasis:names:tc:SAML:2.0:ac:classes:PasswordProtectedTransport</saml:AuthnContextClassRef></saml:AuthnContext></saml:AuthnStatement>` +
    `<saml:AttributeStatement><saml:Attribute Name="email"><saml:AttributeValue>${text(email)}</saml:AttributeValue></saml:Attribute><saml:Attribute Name="displayName"><saml:AttributeValue>${text(name)}</saml:AttributeValue></saml:Attribute></saml:AttributeStatement>`;
  const open = `<saml:Assertion xmlns:saml="${SAML.assertion}" ID="${attr(id)}" IssueInstant="${instant(now)}" Version="2.0">`;
  const digest = createHash("sha256").update(`${open}${issuer}${rest}</saml:Assertion>`).digest("base64");
  const signedInfo =
    `<ds:SignedInfo xmlns:ds="${SAML.dsig}"><ds:CanonicalizationMethod Algorithm="${SAML.excC14n}"></ds:CanonicalizationMethod>` +
    `<ds:SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"></ds:SignatureMethod>` +
    `<ds:Reference URI="#${attr(id)}"><ds:Transforms><ds:Transform Algorithm="http://www.w3.org/2000/09/xmldsig#enveloped-signature"></ds:Transform><ds:Transform Algorithm="${SAML.excC14n}"></ds:Transform></ds:Transforms>` +
    `<ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>${digest}</ds:DigestValue></ds:Reference></ds:SignedInfo>`;
  const value = createSign("RSA-SHA256").update(signedInfo).sign(samlKeys.privateKey, "base64");
  const signature = `<ds:Signature xmlns:ds="${SAML.dsig}">${signedInfo}<ds:SignatureValue>${value}</ds:SignatureValue><ds:KeyInfo><ds:X509Data><ds:X509Certificate>${SAML_CERTIFICATE}</ds:X509Certificate></ds:X509Data></ds:KeyInfo></ds:Signature>`;
  return `${open}${issuer}${signature}${rest}</saml:Assertion>`;
}

// A sign-in started here, as an app launcher sends it: no request, so no InResponseTo.
function samlLaunch(params) {
  const acs = params.get("acs");
  const audience = params.get("audience");
  if (!acs || !audience) throw new BadRequest("acs and audience are required");
  const form = new URLSearchParams({ login_email: params.get("email") ?? "", login_name: params.get("name") ?? "" });
  return samlPost({ acs, audience }, form);
}

function samlAnswer(form) {
  return samlPost(samlRequest(form), form);
}

function samlPost(asked, form) {
  const now = new Date();
  const assertion = signedAssertion({
    id: `_a${randomUUID().replaceAll("-", "")}`,
    request: asked.id,
    acs: asked.acs,
    audience: asked.audience,
    email: form.get("login_email") ?? "",
    name: form.get("login_name") ?? "",
    now,
  });
  const response =
    `<samlp:Response xmlns:samlp="${SAML.protocol}" xmlns:saml="${SAML.assertion}" ID="_r${randomUUID().replaceAll("-", "")}" Version="2.0" IssueInstant="${instant(now)}" Destination="${attr(asked.acs)}"${asked.id ? ` InResponseTo="${attr(asked.id)}"` : ""}>` +
    `<saml:Issuer>${text(SAML.entityId)}</saml:Issuer><samlp:Status><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Success"/></samlp:Status>${assertion}</samlp:Response>`;
  const relay = form.get("RelayState");
  const hidden = relay ? `<input type="hidden" name="RelayState" value="${escape(relay)}">` : "";
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Signing in</title></head><body onload="document.forms[0].submit()"><form method="post" action="${escape(asked.acs)}"><input type="hidden" name="SAMLResponse" value="${escape(Buffer.from(response).toString("base64"))}">${hidden}<noscript><button type="submit">Continue</button></noscript></form></body></html>`;
}

function samlSignInPage(params) {
  samlRequest(params);
  const hidden = [...params].map(([name, value]) => `<input type="hidden" name="${escape(name)}" value="${escape(value)}">`).join("");
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Mock SAML identity provider</title></head><body><main><h1>Mock SAML identity provider</h1><form method="post" action="/saml/sso">${hidden}<label>Email <input name="login_email" type="email" required></label><label>Name <input name="login_name" required></label><button type="submit">Sign in</button></form></main></body></html>`;
}

async function readForm(req) {
  const chunks = [];
  for await (const chunk of req) chunks.push(chunk);
  return new URLSearchParams(Buffer.concat(chunks).toString("utf8"));
}

async function handle(req, res) {
  const url = new URL(req.url ?? "/", ISSUER);
  if (url.pathname === "/healthz") return send(res, 200, { status: "ok" });
  if (url.pathname === "/.well-known/openid-configuration") return send(res, 200, discovery());
  if (url.pathname === "/jwks") return send(res, 200, { keys: [{ ...publicKey.export({ format: "jwk" }), kid: KEY_ID, alg: "RS256", use: "sig" }] });
  if (url.pathname === "/authorize" && req.method === "GET") return send(res, 200, signInPage(url.searchParams));
  if (url.pathname === "/authorize" && req.method === "POST") {
    const result = authorize(await readForm(req));
    return result.location ? send(res, 303, "", { location: result.location }) : send(res, 400, { error: "invalid_request", error_description: result.error });
  }
  if (url.pathname === "/token" && req.method === "POST") {
    const [status, body] = token(req, await readForm(req));
    return send(res, status, body);
  }
  if (url.pathname === "/saml/metadata") {
    res.writeHead(200, { "content-type": "application/samlmetadata+xml", "cache-control": "no-store" });
    return res.end(samlMetadata());
  }
  try {
    if (url.pathname === "/saml/sso" && req.method === "GET") return send(res, 200, samlSignInPage(url.searchParams));
    if (url.pathname === "/saml/sso" && req.method === "POST") return send(res, 200, samlAnswer(await readForm(req)));
    if (url.pathname === "/saml/launch") return send(res, 200, samlLaunch(url.searchParams));
  } catch (error) {
    if (!(error instanceof BadRequest)) throw error;
    return send(res, 400, { error: "invalid_request", error_description: error.message });
  }
  return send(res, 404, { error: "not_found" });
}

createServer((req, res) => {
  handle(req, res).catch((error) => {
    console.error(error);
    if (!res.headersSent) send(res, 500, { error: "server_error" });
    else res.end();
  });
}).listen(PORT, () => console.log(`mock identity provider ${ISSUER}`));

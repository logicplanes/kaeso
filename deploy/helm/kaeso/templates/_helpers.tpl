{{- define "kaeso.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "kaeso.fullname" -}}
{{- if .Values.fullnameOverride -}}
{{- .Values.fullnameOverride | trunc 63 | trimSuffix "-" -}}
{{- else -}}
{{- $name := default .Chart.Name .Values.nameOverride -}}
{{- if contains $name .Release.Name -}}
{{- .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- else -}}
{{- printf "%s-%s" .Release.Name $name | trunc 63 | trimSuffix "-" -}}
{{- end -}}
{{- end -}}
{{- end -}}

{{- define "kaeso.labels" -}}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" }}
app.kubernetes.io/name: {{ include "kaeso.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
app.kubernetes.io/part-of: kaeso
{{- end -}}

{{/* The labels that select one component's pods: gateway, console, postgres and so on. */}}
{{- define "kaeso.selector" -}}
app.kubernetes.io/name: {{ include "kaeso.name" .root }}
app.kubernetes.io/instance: {{ .root.Release.Name }}
app.kubernetes.io/component: {{ .component }}
{{- end -}}

{{- define "kaeso.image" -}}
{{- $image := .image -}}
{{- $ref := printf "%s/%s" .root.Values.image.registry $image.repository -}}
{{- if $image.digest -}}
{{- printf "%s@%s" $ref $image.digest -}}
{{- else -}}
{{- printf "%s:%s" $ref (default .root.Chart.AppVersion $image.tag) -}}
{{- end -}}
{{- end -}}

{{- define "kaeso.serviceAccountName" -}}
{{- if .Values.serviceAccount.create -}}
{{- default (include "kaeso.fullname" .) .Values.serviceAccount.name -}}
{{- else -}}
{{- default "default" .Values.serviceAccount.name -}}
{{- end -}}
{{- end -}}

{{- define "kaeso.host" -}}
{{- if .Values.ingress.host -}}
{{- .Values.ingress.host -}}
{{- else -}}
{{- (urlParse (required "set publicUrl, such as https://kaeso.example.com" .Values.publicUrl)).hostname -}}
{{- end -}}
{{- end -}}

{{/*
The model API's own hostname; empty without apiUrl, and when it names publicUrl's host, which the
gateway takes as unset too.
*/}}
{{- define "kaeso.apiHost" -}}
{{- if .Values.apiUrl -}}
{{- $host := (urlParse .Values.apiUrl).hostname | lower -}}
{{- if ne $host ((urlParse .Values.publicUrl).hostname | lower) -}}
{{- $host -}}
{{- end -}}
{{- end -}}
{{- end -}}

{{/* The annotations each Ingress of the chart gets whatever its host. */}}
{{- define "kaeso.ingressAnnotations" -}}
{{- if and .Values.ingress.tls.enabled .Values.ingress.tls.certManager.issuer }}
{{- if eq .Values.ingress.tls.certManager.kind "Issuer" }}
cert-manager.io/issuer: {{ .Values.ingress.tls.certManager.issuer | quote }}
{{- else }}
cert-manager.io/cluster-issuer: {{ .Values.ingress.tls.certManager.issuer | quote }}
{{- end }}
{{- end }}
{{- if contains "nginx" .Values.ingress.className }}
# Streams can be silent for minutes, and images and audio are large: ingress-nginx's
# defaults of 60 seconds and 1 MiB would cut them.
nginx.ingress.kubernetes.io/proxy-read-timeout: {{ .Values.ingress.streamTimeoutSeconds | quote }}
nginx.ingress.kubernetes.io/proxy-send-timeout: {{ .Values.ingress.streamTimeoutSeconds | quote }}
nginx.ingress.kubernetes.io/proxy-body-size: "64m"
nginx.ingress.kubernetes.io/proxy-buffering: "off"
nginx.ingress.kubernetes.io/proxy-request-buffering: "off"
{{- end }}
{{- end -}}

{{/* The Secret that holds the chart's own credentials: master keys and the bundled stores'. */}}
{{- define "kaeso.generatedSecret" -}}
{{- printf "%s-generated" (include "kaeso.fullname" .) -}}
{{- end -}}

{{/*
"true" when the chart runs this store itself: its own bundled.<store>.enabled when set, otherwise
bundled.enabled. Empty when the store comes from the operator.
*/}}
{{- define "kaeso.bundles" -}}
{{- $values := .root.Values -}}
{{- $own := get (index $values.bundled .store) "enabled" -}}
{{- $bundled := ternary $own $values.bundled.enabled (kindIs "bool" $own) -}}
{{- if $bundled -}}
{{- with (index $values .store).existingSecret -}}
{{- fail (printf "%s is both bundled and given %s.existingSecret (%s): set bundled.%s.enabled to false to use the Secret, or remove %s.existingSecret to bundle it" $.store $.store . $.store $.store) -}}
{{- end -}}
true
{{- end -}}
{{- end -}}

{{/* The stores the chart runs itself, as a JSON list in the order postgres, clickhouse, valkey. */}}
{{- define "kaeso.bundledStores" -}}
{{- $stores := list -}}
{{- range list "postgres" "clickhouse" "valkey" -}}
{{- if include "kaeso.bundles" (dict "root" $ "store" .) -}}
{{- $stores = append $stores . -}}
{{- end -}}
{{- end -}}
{{- toJson $stores -}}
{{- end -}}

{{/* Where each connection URL comes from: the bundled stores' Secret, or the operator's. */}}
{{- define "kaeso.storeUrl" -}}
{{- $root := .root -}}
{{- if include "kaeso.bundles" . -}}
name: {{ include "kaeso.generatedSecret" $root }}
key: {{ .store }}-url
{{- else -}}
{{- $store := index $root.Values .store -}}
{{- $hint := ternary (printf "bundled.%s.enabled to true to bundle it" .store) "bundled.enabled to try Kaeso out" (and $root.Values.bundled.enabled true) -}}
name: {{ required (printf "set %s.existingSecret to the Secret with its URL, or %s" .store $hint) $store.existingSecret }}
key: {{ $store.key }}
{{- end -}}
{{- end -}}

{{- define "kaeso.masterKeysSecret" -}}
{{- default (include "kaeso.generatedSecret" .) .Values.masterKeys.existingSecret -}}
{{- end -}}

{{- define "kaeso.masterKeysKey" -}}
{{- if .Values.masterKeys.existingSecret -}}{{ .Values.masterKeys.key }}{{- else -}}master-keys{{- end -}}
{{- end -}}

{{/* The gateway's environment, which the migration Job shares so both read the same settings. */}}
{{- define "kaeso.gatewayEnv" -}}
- name: KAESO_PUBLIC_URL
  value: {{ required "set publicUrl, such as https://kaeso.example.com" .Values.publicUrl | quote }}
{{- $closed := eq (toString .Values.publicUrlServesApi) "false" }}
{{- if and $closed (not (include "kaeso.apiHost" .)) }}
{{- fail "set apiUrl, such as https://llm.example.com: publicUrlServesApi is false, so the model API needs a hostname of its own" }}
{{- end }}
{{- if .Values.apiUrl }}
- name: KAESO_API_URL
  value: {{ .Values.apiUrl | quote }}
{{- if $closed }}
- name: KAESO_PUBLIC_URL_SERVES_API
  value: "false"
{{- end }}
{{- end }}
- name: KAESO_UPDATES_INSTALLED_WITH
  value: helm
- name: KAESO_LOG_FORMAT
  value: json
- name: KAESO_TRUSTED_PROXIES
  value: {{ .Values.gateway.trustedProxies | quote }}
{{- $extra := list }}
{{- range .Values.gateway.extraEnv }}{{ $extra = append $extra .name }}{{ end }}
{{- if or (hasKey .Values.gateway.env "KAESO_SEARCH_ENGINES") (hasKey .Values.gateway.config "search_engines") (has "KAESO_SEARCH_ENGINES" $extra) }}
{{- fail "set searchEngines instead: the console reads it too" }}
{{- end }}
{{- if or (hasKey .Values.gateway.env "KAESO_API_URL") (hasKey .Values.gateway.config "api_url") (has "KAESO_API_URL" $extra) }}
{{- fail "set apiUrl instead: the Ingress and the HTTPRoute read it too" }}
{{- end }}
{{- if or (hasKey .Values.gateway.env "KAESO_PUBLIC_URL_SERVES_API") (hasKey .Values.gateway.config "public_url_serves_api") (has "KAESO_PUBLIC_URL_SERVES_API" $extra) }}
{{- fail "set publicUrlServesApi instead: the chart checks it with apiUrl" }}
{{- end }}
- name: KAESO_SEARCH_ENGINES
  value: {{ .Values.searchEngines | quote }}
{{- $idle := "KAESO_SERVER_HEADER_READ_TIMEOUT" }}
{{- $idleSet := or (hasKey .Values.gateway.env $idle) (has $idle $extra) .Values.gateway.extraEnvFrom (dig "server" "header_read_timeout" "" .Values.gateway.config) }}
{{- if and .Values.ingress.enabled (contains "nginx" .Values.ingress.className) (not $idleSet) }}
# Longer than the 60 seconds ingress-nginx keeps an idle connection to the gateway: it answers a POST with
# 502 when the gateway closes the connection it was just sent on.
- name: {{ $idle }}
  value: 75s
{{- end }}
{{- /* The pod's time to stop, less the pause before the signal and what the gateway needs after its last stream. */}}
{{- $streams := sub (int .Values.gateway.terminationGracePeriodSeconds) (add 35 (int .Values.gateway.preStopSeconds)) }}
{{- $grace := "KAESO_SHUTDOWN_GRACE" }}
{{- $graceSet := or (hasKey .Values.gateway.env $grace) (has $grace $extra) .Values.gateway.extraEnvFrom (hasKey .Values.gateway.config "shutdown_grace") }}
{{- if and (gt $streams 30) (not $graceSet) }}
- name: {{ $grace }}
  value: {{ printf "%ds" $streams | quote }}
{{- end }}
{{- if .Values.gateway.metrics.enabled }}
- name: KAESO_METRICS_LISTEN
  value: {{ printf "0.0.0.0:%v" .Values.gateway.metrics.port | quote }}
{{- end }}
- name: KAESO_MASTER_KEYS_FILE
  value: /run/secrets/kaeso/master-keys
- name: KAESO_POSTGRES_URL
  valueFrom:
    secretKeyRef:
      {{- include "kaeso.storeUrl" (dict "root" . "store" "postgres") | nindent 6 }}
{{- if or (include "kaeso.bundles" (dict "root" . "store" "clickhouse")) .Values.clickhouse.existingSecret }}
- name: KAESO_CLICKHOUSE_URL
  valueFrom:
    secretKeyRef:
      {{- include "kaeso.storeUrl" (dict "root" . "store" "clickhouse") | nindent 6 }}
{{- end }}
- name: KAESO_VALKEY_URL
  valueFrom:
    secretKeyRef:
      {{- include "kaeso.storeUrl" (dict "root" . "store" "valkey") | nindent 6 }}
{{- if .Values.valkey.ca }}
- name: KAESO_VALKEY_CA
  value: {{ .Values.valkey.ca | quote }}
{{- end }}
- name: KAESO_MAIL_TRANSPORT
  value: {{ .Values.mail.transport | quote }}
{{- with .Values.mail.smtp }}
{{- if .host }}
- name: KAESO_SMTP_HOST
  value: {{ .host | quote }}
{{- end }}
- name: KAESO_SMTP_PORT
  value: {{ .port | quote }}
- name: KAESO_SMTP_TLS
  value: {{ .tls | quote }}
{{- if .user }}
- name: KAESO_SMTP_USER
  value: {{ .user | quote }}
{{- end }}
{{- if .from }}
- name: KAESO_SMTP_FROM
  value: {{ .from | quote }}
{{- end }}
{{- if .password.existingSecret }}
- name: KAESO_SMTP_PASSWORD
  valueFrom:
    secretKeyRef:
      name: {{ .password.existingSecret }}
      key: {{ .password.key }}
{{- end }}
{{- end }}
{{- if .Values.mail.setupEmail }}
- name: KAESO_SETUP_EMAIL
  value: {{ .Values.mail.setupEmail | quote }}
{{- end }}
{{- if .Values.gateway.config }}
- name: KAESO_CONFIG
  value: /etc/kaeso/kaeso.toml
{{- end }}
{{- range $name, $value := .Values.gateway.env }}
- name: {{ $name }}
  value: {{ $value | toString | quote }}
{{- end }}
{{- with .Values.gateway.extraEnv }}
{{ toYaml . }}
{{- end }}
{{- end -}}

{{/* The gateway's volumes and mounts: the master keys as a file, and the configuration file. */}}
{{- define "kaeso.gatewayVolumes" -}}
- name: master-keys
  secret:
    secretName: {{ include "kaeso.masterKeysSecret" .root }}
    defaultMode: 0440
    items:
      - key: {{ include "kaeso.masterKeysKey" .root }}
        path: master-keys
{{- if .root.Values.gateway.config }}
- name: config
  configMap:
    name: {{ .configMap }}
{{- end }}
{{- end -}}

{{- define "kaeso.gatewayMounts" -}}
- name: master-keys
  mountPath: /run/secrets/kaeso
  readOnly: true
{{- if .Values.gateway.config }}
- name: config
  mountPath: /etc/kaeso
  readOnly: true
{{- end }}
{{- end -}}

{{/*
A TOML document from a map of settings: tables for maps, quoted strings, bare numbers and
booleans, and arrays of plain values.
*/}}
{{- define "kaeso.toml" -}}
{{- $tables := dict -}}
{{- range $key, $value := .values -}}
{{- if kindIs "map" $value -}}
{{- $_ := set $tables $key $value -}}
{{- else }}
{{ $key }} = {{ include "kaeso.tomlValue" $value }}
{{- end -}}
{{- end -}}
{{- range $key, $value := $tables }}
[{{ if $.prefix }}{{ $.prefix }}.{{ end }}{{ $key }}]
{{- include "kaeso.toml" (dict "values" $value "prefix" (ternary (printf "%s.%s" $.prefix $key) $key (ne $.prefix ""))) }}
{{- end -}}
{{- end -}}

{{- define "kaeso.tomlValue" -}}
{{- if kindIs "string" . -}}
{{- toJson . -}}
{{- else if kindIs "slice" . -}}
[{{ range $i, $v := . }}{{ if $i }}, {{ end }}{{ include "kaeso.tomlValue" $v }}{{ end }}]
{{- else if kindIs "float64" . -}}
{{- if eq (floor .) . }}{{ int64 . }}{{ else }}{{ . }}{{ end -}}
{{- else -}}
{{- . -}}
{{- end -}}
{{- end -}}

{{/*
The paths of the model APIs, as prefixes: all that apiUrl's host serves.
*/}}
{{- define "kaeso.modelApiPaths" -}}
{{- list "/v1" "/v1beta" "/v2" | toJson -}}
{{- end -}}

{{/*
The paths the gateway answers, as prefixes: the model APIs, the Platform API, the MCP portal, the
sign-in of agents and what sources report. Everything else is the console's.
*/}}
{{- define "kaeso.gatewayPaths" -}}
{{- concat (include "kaeso.modelApiPaths" . | fromJsonArray) (list "/platform" "/mcp" "/oauth" "/ingest" "/.well-known/oauth-authorization-server" "/.well-known/oauth-protected-resource") | toJson -}}
{{- end -}}

{{/* A list as the edge takes it: separated by spaces, whether it was written with commas or spaces. */}}
{{- define "kaeso.spaced" -}}
{{- . | replace "," " " | splitList " " | compact | join " " -}}
{{- end -}}

{{/* The proxies whose headers the edge believes. A network of every address would let each caller choose its own. */}}
{{- define "kaeso.edgeTrustedProxies" -}}
{{- $networks := include "kaeso.spaced" .Values.edge.trustedProxies -}}
{{- range splitList " " $networks -}}
{{- if hasSuffix "/0" . -}}
{{- fail (printf "edge.trustedProxies holds %s, so every caller could choose its own address: name the network of the tunnel or load balancer in front of the edge" .) -}}
{{- end -}}
{{- end -}}
{{- $networks -}}
{{- end -}}

{{/* A bundled store's StatefulSet volume claim. */}}
{{- define "kaeso.bundledClaim" -}}
volumeClaimTemplates:
  - metadata:
      name: data
    spec:
      accessModes: [ReadWriteOnce]
      {{- with .root.Values.bundled.storageClass }}
      storageClassName: {{ . }}
      {{- end }}
      resources:
        requests:
          storage: {{ .size }}
{{- end -}}

{{- define "kaeso.generatedRef" -}}
secretKeyRef:
  name: {{ include "kaeso.generatedSecret" .root }}
  key: {{ .key }}
{{- end -}}

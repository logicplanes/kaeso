// Made-up MCP servers as real ones write themselves: descriptions meant for the model that calls the tool, with their parameters under
// "Args:", and schemas from bare to nested. The seed adds them, so the console's pages about tools show what people really meet.

const PROPERTY = `site_url: Exact property from list_properties (e.g. "https://example.com/" or "sc-domain:example.com"). A domain property covers all subdomains; use it and filter by page to look at one of them.`;
const reads = { readOnlyHint: true, openWorldHint: true };
const text = (title, rest = {}) => ({ type: "string", title, ...rest });
const site = { site_url: text("Site Url") };
const days = { type: "integer", title: "Days", default: 28 };

const insights = [
  {
    name: "batch_page_inspection",
    description: `Inspect multiple pages in one batch (within the API's limits).

Pages are inspected at the same time, so a full batch stays well under a client's timeout, even for large domain properties.

Args:
    ${PROPERTY}
    urls: List of pages to inspect, one per line`,
    inputSchema: { type: "object", properties: { ...site, urls: text("Urls") }, required: ["site_url", "urls"] },
    annotations: reads,
  },
  {
    name: "check_indexing_issues",
    description: `Check for indexing issues across multiple pages.

Args:
    ${PROPERTY}
    urls: List of pages to check, one per line`,
    inputSchema: { type: "object", properties: { ...site, urls: text("Urls") }, required: ["site_url", "urls"] },
    annotations: reads,
  },
  {
    name: "compare_search_periods",
    description: `Compare search data between two periods of time.

Direction: period 1 is the one you look at and period 2 is the one you compare it with. All differences are period 1 relative to period 2. A positive value means that period 1 did better: more clicks, more impressions or a better (lower) average position. Percentages are null when period 2 is zero.

Args:
    ${PROPERTY}
    period1_start: First day of the period you look at (YYYY-MM-DD)
    period1_end: Last day of the period you look at (YYYY-MM-DD)
    period2_start: First day of the period to compare with (YYYY-MM-DD)
    period2_end: Last day of the period to compare with (YYYY-MM-DD)
    dimensions: What to group by (default: query)
    limit: Number of top results to compare (default: 10)`,
    inputSchema: {
      type: "object",
      properties: {
        ...site,
        period1_start: text("Period1 Start"),
        period1_end: text("Period1 End"),
        period2_start: text("Period2 Start"),
        period2_end: text("Period2 End"),
        dimensions: { type: "string", enum: ["query", "page", "country", "device"], default: "query" },
        limit: { type: "integer", default: 10 },
      },
      required: ["site_url", "period1_start", "period1_end", "period2_start", "period2_end"],
    },
    annotations: reads,
  },
  {
    name: "connection_status",
    description: "Check whether an account is connected, and get the link to sign in.",
    inputSchema: { type: "object", properties: {} },
    annotations: { readOnlyHint: true, openWorldHint: false },
  },
  {
    name: "delete_site",
    description: `Remove a site from the properties of the connected account.

Args:
    ${PROPERTY}`,
    inputSchema: { type: "object", properties: site, required: ["site_url"] },
    annotations: { destructiveHint: true, idempotentHint: true, openWorldHint: true },
  },
  {
    name: "get_search_analytics",
    description: `Get search data for a property, with sorting, filters and pages.

Args:
    ${PROPERTY}
    days: Number of days to look back (default: 28)

Returns:
    A table with clicks, impressions, click rate and position.`,
    inputSchema: {
      type: "object",
      properties: {
        ...site,
        days,
        sort: {
          type: "object",
          description: "How the rows are ordered.",
          properties: {
            by: { type: "string", enum: ["clicks", "impressions", "rate", "position"], description: "The column to sort by." },
            descending: { type: "boolean", default: true },
          },
          required: ["by"],
        },
        filters: {
          type: "array",
          description: "Conditions every row has to meet.",
          items: {
            type: "object",
            properties: { field: { type: "string" }, operator: { type: "string", enum: ["equals", "contains", "excludes"] }, value: { type: "string" } },
            required: ["field", "value"],
          },
        },
      },
      required: ["site_url"],
    },
    annotations: reads,
  },
  {
    name: "get_performance_overview",
    description: `Get an overview of how a property does in search.

Args:
    ${PROPERTY}
    days: Number of days to look back (default: 28)`,
    inputSchema: { type: "object", properties: { ...site, days }, required: ["site_url"] },
    annotations: reads,
  },
  {
    name: "get_sitemaps",
    description: `List all sitemaps of a property.

Args:
    ${PROPERTY}`,
    inputSchema: { type: "object", properties: site, required: ["site_url"] },
    annotations: reads,
  },
  {
    name: "list_properties",
    description: "Lists the properties the connected account can see.",
    inputSchema: { type: "object", properties: {} },
    annotations: reads,
  },
  {
    name: "submit_sitemap",
    description: `Submit a new sitemap, or an existing one again.

Args:
    ${PROPERTY}
    sitemap_url: Address of the sitemap`,
    inputSchema: { type: "object", properties: { ...site, sitemap_url: text("Sitemap Url") }, required: ["site_url", "sitemap_url"] },
    annotations: { readOnlyHint: false, destructiveHint: false, openWorldHint: true },
  },
];

const web = [
  {
    name: "fetch_page",
    title: "Fetch a page",
    description: `Read a web page as clean Markdown. Use it after search_web when the summary isn't enough, or for any address you know.

Best for: Reading whole pages. Several addresses fit in one call.
Returns: The page's text and its title.`,
    inputSchema: {
      type: "object",
      properties: { urls: { type: "array", items: { type: "string", format: "uri" }, description: "Addresses to read." } },
      required: ["urls"],
    },
    annotations: reads,
  },
  {
    name: "search_web",
    title: "Search the web",
    description: `Search the web for any topic and get text that is ready to use.

Best for: Current facts, news, people and companies.
Returns: The best results with a summary each.`,
    inputSchema: {
      type: "object",
      properties: {
        query: { type: "string", description: "What to look for, in plain words." },
        results: { type: "integer", description: "How many results to return.", default: 8, minimum: 1, maximum: 50 },
      },
      required: ["query"],
    },
    annotations: reads,
  },
];

const tracker = [
  {
    name: "create_issue",
    title: "Create issue",
    description: "Create an issue in a team's backlog.",
    inputSchema: {
      type: "object",
      properties: {
        title: { type: "string" },
        body: { type: "string", description: "Markdown." },
        assignee: { anyOf: [{ type: "string", format: "email" }, { type: "null" }], default: null, description: "Who does it." },
        priority: { type: "string", enum: ["urgent", "high", "normal", "low"], default: "normal" },
      },
      required: ["title"],
    },
    annotations: { readOnlyHint: false, destructiveHint: false },
  },
  {
    name: "delete_issue",
    title: "Delete issue",
    description: "Delete an issue with its comments and files.",
    inputSchema: { type: "object", properties: { id: { type: "string", description: "The issue's id." } }, required: ["id"] },
    annotations: { destructiveHint: true },
  },
  {
    name: "search_issues",
    title: "Search issues",
    description: "Find issues by text, label, assignee or state.",
    inputSchema: { type: "object", properties: { query: { type: "string" } }, required: ["query"] },
    annotations: { readOnlyHint: true },
  },
  { name: "sync", inputSchema: { type: "object" } },
];

/** By the path the server answers under. */
export const SAMPLES = {
  "/web/mcp": { info: { name: "sample-web", title: "Web search", version: "1.4.0" }, tools: web },
  "/insights/mcp": { info: { name: "sample-insights", title: "Search insights", version: "0.9.2" }, tools: insights },
  "/tracker/mcp": { info: { name: "sample-tracker", title: "Issue tracker", version: "3.1.0" }, tools: tracker },
};

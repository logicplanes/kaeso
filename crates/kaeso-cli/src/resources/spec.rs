use reqwest::Method;
use serde_json::Value;

pub struct Group {
    pub name: &'static str,
    pub aliases: Vec<&'static str>,
    pub about: String,
    pub commands: Vec<Cmd>,
    pub groups: Vec<Group>,
}

impl Group {
    pub fn new(name: &'static str, about: String) -> Group {
        Group {
            name,
            aliases: Vec::new(),
            about,
            commands: Vec::new(),
            groups: Vec::new(),
        }
    }

    pub fn alias(mut self, alias: &'static str) -> Group {
        self.aliases.push(alias);
        self
    }

    pub fn cmd(mut self, cmd: Cmd) -> Group {
        self.commands.push(cmd);
        self
    }

    pub fn group(mut self, group: Group) -> Group {
        self.groups.push(group);
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Int,
    Bool,
    Switch,
    Many,
    Numbers,
    Json,
    SecretFile,
    // A day as YYYY-MM-DD, or today or yesterday, in the instance's time zone.
    Day,
    // A time as RFC 3339, or a day as above for its start.
    Time,
    // When a key ends, as days, a day or never: it sets `expires_in_days` or `expires_on`.
    Expiry,
    // A price per web search, which joins the unit prices --body gives.
    PerSearch,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum To {
    Path,
    Query(&'static str),
    Body(&'static str),
}

// How a name a person types becomes the id the API takes: the list it is looked up in, the
// fields it may match, and where the id stands.
#[derive(Clone, Copy)]
pub struct Lookup {
    pub list: &'static str,
    pub paged: bool,
    pub by: &'static [&'static str],
    pub id: &'static str,
    // What its ids start with, several set apart by `|`.
    pub prefix: &'static str,
    pub command: &'static str,
}

pub struct Param {
    pub id: &'static str,
    pub positional: bool,
    pub value: String,
    pub help: String,
    pub kind: Kind,
    pub to: To,
    pub required: bool,
    pub choices: &'static [&'static str],
    // A choice only a console session can make: not offered, and answered with the page.
    pub console: Option<(&'static str, Page)>,
    pub lookup: Option<Lookup>,
    pub also: Option<(&'static str, &'static str)>,
    // The flag that picks another path, and whether this goes with it or only without it.
    pub when: Option<(&'static str, bool)>,
    pub default: Option<&'static str>,
    // The API wants the field in every change; left out, it stays as the resource has it.
    pub kept: bool,
}

impl Param {
    fn new(id: &'static str, positional: bool, value: String, help: String, to: To) -> Param {
        Param {
            id,
            positional,
            value,
            help,
            kind: Kind::Text,
            to,
            required: positional,
            choices: &[],
            console: None,
            lookup: None,
            also: None,
            when: None,
            default: None,
            kept: false,
        }
    }

    pub fn arg(id: &'static str, value: String, help: String) -> Param {
        Param::new(id, true, value, help, To::Path)
    }

    pub fn body_arg(id: &'static str, value: String, help: String) -> Param {
        Param::new(id, true, value, help, To::Body(id))
    }

    pub fn body(id: &'static str, field: &'static str, value: String, help: String) -> Param {
        Param::new(id, false, value, help, To::Body(field))
    }

    pub fn query(id: &'static str, field: &'static str, value: String, help: String) -> Param {
        Param::new(id, false, value, help, To::Query(field))
    }

    // A path segment given as an option instead of an argument.
    pub fn flagged(mut self) -> Param {
        self.positional = false;
        self.required = false;
        self
    }

    pub fn to_query(mut self, name: &'static str) -> Param {
        self.to = To::Query(name);
        self
    }

    pub fn day(mut self) -> Param {
        self.kind = Kind::Day;
        self
    }

    pub fn time(mut self) -> Param {
        self.kind = Kind::Time;
        self
    }

    pub fn to_body(mut self, field: &'static str) -> Param {
        self.to = To::Body(field);
        self
    }

    // A body field that goes along whenever this one is given.
    pub fn also(mut self, field: &'static str, value: &'static str) -> Param {
        self.also = Some((field, value));
        self
    }

    pub fn on(mut self, flag: &'static str) -> Param {
        self.when = Some((flag, true));
        self
    }

    pub fn off(mut self, flag: &'static str) -> Param {
        self.when = Some((flag, false));
        self
    }

    pub fn default(mut self, value: &'static str) -> Param {
        self.default = Some(value);
        self
    }

    pub fn kept(mut self) -> Param {
        self.kept = true;
        self
    }

    pub fn secret_file(self) -> Param {
        self.kind(Kind::SecretFile)
    }

    pub fn kind(mut self, kind: Kind) -> Param {
        self.kind = kind;
        self
    }

    pub fn int(self) -> Param {
        self.kind(Kind::Int)
    }

    pub fn bool(self) -> Param {
        self.kind(Kind::Bool)
    }

    pub fn switch(self) -> Param {
        self.kind(Kind::Switch)
    }

    pub fn many(self) -> Param {
        self.kind(Kind::Many)
    }

    pub fn json(self) -> Param {
        self.kind(Kind::Json)
    }

    pub fn required(mut self) -> Param {
        self.required = true;
        self
    }

    pub fn optional(mut self) -> Param {
        self.required = false;
        self
    }

    pub fn choices(mut self, choices: &'static [&'static str]) -> Param {
        self.choices = choices;
        self
    }

    pub fn in_console(mut self, choice: &'static str, path: &'static str, name: String) -> Param {
        self.console = Some((
            choice,
            Page {
                path,
                name,
                platform_key: false,
            },
        ));
        self
    }

    pub fn lookup(mut self, lookup: Lookup) -> Param {
        self.lookup = Some(lookup);
        self
    }
}

#[derive(Clone, Copy)]
pub enum Fmt {
    Text,
    Date,
    Time,
    Ago,
    Count,
    Ms,
    With(fn(&Value) -> String),
}

pub struct Col {
    pub head: String,
    pub at: &'static str,
    pub fmt: Fmt,
}

pub fn col(head: String, at: &'static str) -> Col {
    Col {
        head,
        at,
        fmt: Fmt::Text,
    }
}

impl Col {
    pub fn fmt(mut self, fmt: Fmt) -> Col {
        self.fmt = fmt;
        self
    }

    pub fn date(self) -> Col {
        self.fmt(Fmt::Date)
    }

    pub fn time(self) -> Col {
        self.fmt(Fmt::Time)
    }

    pub fn ago(self) -> Col {
        self.fmt(Fmt::Ago)
    }

    pub fn count(self) -> Col {
        self.fmt(Fmt::Count)
    }

    pub fn with(self, f: fn(&Value) -> String) -> Col {
        self.fmt(Fmt::With(f))
    }
}

pub enum View {
    // A list under `key` in the JSON output. `page` is how many a paged list shows when
    // --limit is absent; `None` reads to the end.
    List {
        key: &'static str,
        columns: Vec<Col>,
        empty: String,
        paged: bool,
        page: Option<usize>,
    },
    Item {
        at: &'static str,
        fields: Vec<Col>,
    },
    // An answer that holds a secret shown this once, at `secret`; the thing it belongs to is
    // at `at`.
    Secret {
        secret: &'static str,
        at: &'static str,
        fields: Vec<Col>,
    },
    Gone {
        flag: &'static str,
    },
    Download,
    Follow,
}

// A field that holds only an id, inside the object at `within`, and the list its name is in:
// people get the name, at `<field>_name`, and `--json` the answer as it came.
pub struct Names {
    pub within: &'static str,
    pub field: &'static str,
    pub lookup: Lookup,
}

pub struct Cmd {
    pub name: &'static str,
    pub aliases: Vec<&'static str>,
    pub about: String,
    pub method: Method,
    pub path: &'static str,
    pub alt: Vec<(&'static str, &'static str)>,
    pub params: Vec<Param>,
    pub view: View,
    pub confirm: Option<fn(&str) -> String>,
    pub done: Option<String>,
    /// What to say instead of `done` when this field of the answer is `false`.
    pub not_done: Option<(&'static str, String)>,
    pub body: bool,
    pub fixed: Vec<(&'static str, Value)>,
    pub names: Vec<Names>,
    pub console: Option<Page>,
}

/// Where the console does what a command can't with a sign-in of `kaeso login`: such a sign-in is
/// an agent, and some rights are never given to agents. A platform key has them.
pub struct Page {
    pub path: &'static str,
    pub name: String,
    pub platform_key: bool,
}

impl Cmd {
    pub fn new(
        name: &'static str,
        method: Method,
        path: &'static str,
        about: String,
        view: View,
    ) -> Cmd {
        Cmd {
            name,
            aliases: Vec::new(),
            about,
            method,
            path,
            alt: Vec::new(),
            params: Vec::new(),
            view,
            confirm: None,
            done: None,
            not_done: None,
            body: false,
            fixed: Vec::new(),
            names: Vec::new(),
            console: None,
        }
    }

    pub fn names(mut self, within: &'static str, field: &'static str, lookup: Lookup) -> Cmd {
        self.names.push(Names {
            within,
            field,
            lookup,
        });
        self
    }

    pub fn alias(mut self, alias: &'static str) -> Cmd {
        self.aliases.push(alias);
        self
    }

    pub fn alt(mut self, flag: &'static str, path: &'static str) -> Cmd {
        self.alt.push((flag, path));
        self
    }

    pub fn param(mut self, param: Param) -> Cmd {
        self.params.push(param);
        self
    }

    pub fn params(mut self, params: Vec<Param>) -> Cmd {
        self.params.extend(params);
        self
    }

    pub fn confirm(mut self, question: fn(&str) -> String) -> Cmd {
        self.confirm = Some(question);
        self
    }

    pub fn done(mut self, done: String) -> Cmd {
        self.done = Some(done);
        self
    }

    pub fn done_unless(mut self, field: &'static str, instead: String) -> Cmd {
        self.not_done = Some((field, instead));
        self
    }

    pub fn body(mut self) -> Cmd {
        self.body = true;
        self
    }

    pub fn fixed(mut self, field: &'static str, value: Value) -> Cmd {
        self.fixed.push((field, value));
        self
    }

    /// For a command whose right no agent gets: the console's page for it.
    pub fn in_console(mut self, path: &'static str, name: String) -> Cmd {
        self.console = Some(Page {
            path,
            name,
            platform_key: true,
        });
        self
    }

    pub fn paths(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.path).chain(self.alt.iter().map(|(_, path)| *path))
    }
}

use std::collections::BTreeSet;

use kaeso_core::provider::{self, ProviderId};
use kaeso_core::providers::{
    self as custom, CustomAuth, CustomProvider, DecisionsApi, DecisionsFormat, Draft,
    GENERATION_DIALECTS, ImagePlacement, MediaApi, MoreFormat, OrgProviders, Problem, ProviderRef,
};
use kaeso_core::servers::ServerKind;
use kaeso_kpp::DialectId;

use crate::id;
use crate::problem::Notes;
use crate::reader::{Table, Text, not_one_of, shown};

/// The providers a file can name: the built-in ones and its own.
#[derive(Default)]
pub(crate) struct Providers<'t> {
    pub(crate) known: OrgProviders,
    names: BTreeSet<&'t str>,
}

impl<'t> Providers<'t> {
    pub(crate) fn read(gateway: &mut Table<'t, '_>, notes: &mut Notes) -> Providers<'t> {
        let names = gateway.names("custom_providers").into_iter().collect();
        let mut read = Vec::new();
        for mut entry in gateway.entries("custom_providers", "a custom provider", notes) {
            read.extend(custom_provider(&entry.name, &mut entry.table, notes));
            entry.table.finish(notes);
        }
        Providers {
            known: OrgProviders::new(read),
            names,
        }
    }

    /// The provider `text` names. One the file describes with a mistake isn't unknown as well.
    pub(crate) fn named(&self, text: &Text<'_>, notes: &mut Notes) -> Option<ProviderRef> {
        let found = self.known.get(text.value);
        if self.names.contains(text.value) {
            return found.filter(|p| p.custom().is_some());
        }
        if found.is_none() {
            let given = shown(text.value).unwrap_or_else(|| "This".to_owned());
            let known = provider::PROVIDERS
                .iter()
                .map(|p| p.id)
                .chain(self.names.iter().copied());
            let hint = match crate::reader::nearest(text.value, known) {
                Some(near) => format!("did you mean `{near}`?"),
                None => "describe one of your own under `[gateway.custom_providers]`.".to_owned(),
            };
            notes.error(
                &text.at,
                format!("{given} isn't a provider Kaeso knows; {hint}"),
            );
        }
        found
    }
}

fn custom_provider(
    name: &Text<'_>,
    table: &mut Table<'_, '_>,
    notes: &mut Notes,
) -> Option<CustomProvider> {
    let id = provider_id(name, notes);
    let label = table.text("name", notes);
    let base_url = table.needed(
        "base_url",
        "give the server's address, such as `https://llm.example.com`.",
        notes,
    );
    let auth = table.needed_word::<CustomAuth>(
        "auth",
        "say how Kaeso sends the key, `bearer` or `x_api_key`, or `none` for a server without one.",
        notes,
    );
    let generation = table
        .needed(
            "generation",
            "name the format the server speaks, such as `openai_chat`.",
            notes,
        )
        .and_then(|t| format(&t, "generation", &GENERATION_DIALECTS, notes));
    let embeddings = table
        .text("embeddings", notes)
        .and_then(|t| format(&t, "embeddings", &custom::EMBEDDINGS_DIALECTS, notes));
    let count_tokens = table
        .text("count_tokens", notes)
        .and_then(|t| format(&t, "count_tokens", &custom::COUNTING_DIALECTS, notes));
    let more_formats = more_formats(table, notes);
    let server = table.word::<ServerKind>("server", notes);
    let media = table.words::<MediaApi>("media", notes);
    let misread_media = media.is_none() && table.fields().contains_key("media");
    let decisions = decisions(table, notes);
    if misread_media {
        return None;
    }
    let draft = Draft {
        uuid: id::of("custom_provider", name.value),
        id: id?,
        name: label.as_ref().map_or(name.value, |l| l.value).to_owned(),
        base_url: base_url?.value.to_owned(),
        auth: auth?,
        generation: generation?,
        embeddings,
        count_tokens,
        more_formats,
        server,
        media: media.unwrap_or_else(|| server.map_or_else(Vec::new, |s| s.server().media.to_vec())),
        decisions,
    };
    match CustomProvider::new(draft) {
        Ok(provider) => Some(provider),
        Err(problem) => {
            let (field, message) = refused(problem);
            notes.error(&table.place(field), message);
            None
        }
    }
}

fn provider_id(name: &Text<'_>, notes: &mut Notes) -> Option<ProviderId> {
    let Ok(id) = ProviderId::parse(name.value) else {
        notes.error(
            &name.at,
            "A custom provider's name is its id: lowercase letters and digits with single hyphens between them.",
        );
        return None;
    };
    // A later release may add a provider under an id a file already uses. The file's own one goes
    // first then, as an organization's does, and the file still loads.
    if provider::provider(id.as_str()).is_some() {
        notes.warning(
            &name.at,
            format!("`{id}` is also a built-in provider; the one this file describes is used."),
        );
    } else if custom::is_reserved(id.as_str()) {
        notes.warning(
            &name.at,
            format!(
                "`{id}` is a provider listed in KPMR that Kaeso may add; another name is safer."
            ),
        );
    }
    Some(id)
}

fn format(
    text: &Text<'_>,
    name: &str,
    formats: &[DialectId],
    notes: &mut Notes,
) -> Option<DialectId> {
    let found = formats.iter().find(|d| d.as_str() == text.value).copied();
    if found.is_none() {
        let words: Vec<&str> = formats.iter().map(|d| d.as_str()).collect();
        not_one_of(name, text, &words, notes);
    }
    found
}

fn more_formats(table: &mut Table<'_, '_>, notes: &mut Notes) -> Vec<MoreFormat> {
    let mut read = Vec::new();
    for item in table.list("more_formats", notes).unwrap_or_default() {
        let Some(mut more) = Table::of(item, "a further format", notes) else {
            continue;
        };
        let given = more
            .needed(
                "format",
                "name the format, such as `openai_responses`.",
                notes,
            )
            .and_then(|t| format(&t, "format", &GENERATION_DIALECTS, notes));
        let count_tokens = more.flag("count_tokens", notes).unwrap_or(false);
        more.finish(notes);
        read.extend(given.map(|format| MoreFormat {
            format,
            count_tokens,
        }));
    }
    read
}

fn decisions(table: &mut Table<'_, '_>, notes: &mut Notes) -> Option<DecisionsApi> {
    let mut given = Table::of(table.get("decisions")?, "the decisions API", notes)?;
    let format = given.needed_word::<DecisionsFormat>(
        "format",
        "name it, `system_one` or `openai_decisions`.",
        notes,
    );
    let path = given.text("path", notes);
    let media = given.word::<ImagePlacement>("media", notes);
    given.finish(notes);
    let mut api = DecisionsApi::of(format?);
    if let Some(path) = path {
        path.value.clone_into(&mut api.path);
    }
    if media.is_some() {
        api.media = media;
    }
    Some(api)
}

fn refused(problem: Problem) -> (&'static str, &'static str) {
    match problem {
        Problem::IdTooLong => (
            "",
            "A custom provider's name is its id and has at most 40 characters.",
        ),
        Problem::Name => (
            "name",
            "The name must be 1 to 100 characters, without control characters.",
        ),
        Problem::BaseUrlLength => (
            "base_url",
            "`base_url` must be a URL of at most 2048 characters.",
        ),
        Problem::BaseUrlScheme => (
            "base_url",
            "`base_url` must start with `https://`, or `http://` for an allowed network.",
        ),
        Problem::BaseUrlHost => (
            "base_url",
            "`base_url` must be a full URL with a host, such as `https://llm.example.com`.",
        ),
        Problem::BaseUrlCredentials => (
            "base_url",
            "`base_url` can't hold a user name or password; add a provider key instead.",
        ),
        Problem::BaseUrlQuery => ("base_url", "`base_url` can't have a query or a fragment."),
        Problem::Generation => (
            "generation",
            "`generation` must be `openai_chat`, `openai_responses` or `anthropic_messages`.",
        ),
        Problem::Embeddings => ("embeddings", "`embeddings` must be `openai_embeddings`."),
        Problem::CountTokens => (
            "count_tokens",
            "`count_tokens` must be the `generation` format, which must count tokens.",
        ),
        Problem::MoreFormats => (
            "more_formats",
            "`more_formats` can hold `openai_chat`, `openai_responses` and `anthropic_messages`.",
        ),
        Problem::MoreFormatsCount => (
            "more_formats",
            "`openai_chat` counts no tokens; set its `count_tokens` to `false`.",
        ),
        Problem::DecisionsPath => (
            "decisions.path",
            "`decisions.path` must be a path such as `/v1/systemone`, without a query or `..`.",
        ),
        Problem::DecisionsMedia => (
            "decisions.media",
            "`decisions.media` is only for `system_one`; leave it out for `openai_decisions`.",
        ),
        Problem::DecisionsOff => (
            "decisions",
            "Add `decisions` to `media` to turn decisions on, or leave `decisions` out.",
        ),
    }
}

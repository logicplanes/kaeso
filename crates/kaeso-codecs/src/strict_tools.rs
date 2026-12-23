use kaeso_kpp::{DialectId, ToolDef};

use crate::adapt::Draft;
use crate::codec::EgressCtx;
use crate::openai_responses::namespaces;

/// Leaves `strict: true` out of the function tools of a model whose provider refuses it there
/// (`loose_tools` in the target's profile) and names each tool in `adapted`: the model still gets
/// the tool and its schema, and nothing but the provider's check of the arguments is lost.
pub(crate) fn loosened(d: &mut Draft<'_>, target: DialectId, ctx: &EgressCtx) {
    let prefixes = match target {
        DialectId::OpenAiChat => ctx.chat_profile.request.loose_tools,
        DialectId::AnthropicMessages => ctx.messages_profile.loose_tools,
        DialectId::OpenAiResponses => ctx.responses_profile.loose_tools,
        _ => return,
    };
    if !prefixes.iter().any(|p| d.get().model.starts_with(p)) {
        return;
    }
    let strict: Vec<(usize, String)> = d
        .get()
        .tools
        .iter()
        .enumerate()
        .filter_map(|(i, tool)| match tool {
            ToolDef::Function(f) if f.strict == Some(true) => {
                let path = namespaces::app_path(d.original(), &f.name);
                Some((i, path.unwrap_or(format!("tools[{i}]"))))
            }
            _ => None,
        })
        .collect();
    if strict.is_empty() {
        return;
    }
    let tools = &mut d.edit().tools;
    for (i, _) in &strict {
        if let Some(ToolDef::Function(f)) = tools.get_mut(*i) {
            // Responses tries strict mode for a tool that doesn't say.
            f.strict = (target == DialectId::OpenAiResponses).then_some(false);
        }
    }
    for (_, path) in strict {
        d.adapt(path);
    }
}

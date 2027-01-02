use serde_json::{Value, json};

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Failed,
    Usage,
    NoInstance,
    SignInNeeded,
    PermissionDenied,
    NotFound,
    Conflict,
    RateLimited,
    Unreachable,
    InstanceError,
    Cancelled,
}

impl Code {
    pub const ALL: [Code; 11] = [
        Code::Failed,
        Code::Usage,
        Code::NoInstance,
        Code::SignInNeeded,
        Code::PermissionDenied,
        Code::NotFound,
        Code::Conflict,
        Code::RateLimited,
        Code::Unreachable,
        Code::InstanceError,
        Code::Cancelled,
    ];

    pub fn exit(self) -> u8 {
        match self {
            Code::Failed => 1,
            Code::Usage => 2,
            Code::NoInstance => 3,
            Code::SignInNeeded => 4,
            Code::PermissionDenied => 5,
            Code::NotFound => 6,
            Code::Conflict => 7,
            Code::RateLimited => 8,
            Code::Unreachable => 9,
            Code::InstanceError => 10,
            Code::Cancelled => 11,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Code::Failed => "failed",
            Code::Usage => "usage",
            Code::NoInstance => "no_instance",
            Code::SignInNeeded => "sign_in_needed",
            Code::PermissionDenied => "permission_denied",
            Code::NotFound => "not_found",
            Code::Conflict => "conflict",
            Code::RateLimited => "rate_limited",
            Code::Unreachable => "unreachable",
            Code::InstanceError => "instance_error",
            Code::Cancelled => "cancelled",
        }
    }
}

// Why something about a local install failed or needs attention, for a program that reads
// `--events` or `kaeso local check`. The names are a contract with the apps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    DockerMissing,
    DockerStopped,
    DockerNotAllowed,
    DockerOld,
    OtherDocker,
    WindowsContainers,
    ComposeMissing,
    ComposeOld,
    Architecture,
    MemoryLow,
    DiskFull,
    PortTaken,
    NameInvalid,
    ReleaseUnreachable,
    ReleaseUnknown,
    ImageUnreachable,
    DidNotStart,
    NoAnswer,
    StepsByHand,
    NeverBack,
    UpdateRunning,
    LocalServersUnreachable,
    LocalServersNotInEffect,
    Cancelled,
}

impl Reason {
    pub fn name(self) -> &'static str {
        match self {
            Reason::DockerMissing => "docker_missing",
            Reason::DockerStopped => "docker_stopped",
            Reason::DockerNotAllowed => "docker_not_allowed",
            Reason::DockerOld => "docker_old",
            Reason::OtherDocker => "other_docker",
            Reason::WindowsContainers => "windows_containers",
            Reason::ComposeMissing => "compose_missing",
            Reason::ComposeOld => "compose_old",
            Reason::Architecture => "architecture",
            Reason::MemoryLow => "memory_low",
            Reason::DiskFull => "disk_full",
            Reason::PortTaken => "port_taken",
            Reason::NameInvalid => "name_invalid",
            Reason::ReleaseUnreachable => "release_unreachable",
            Reason::ReleaseUnknown => "release_unknown",
            Reason::ImageUnreachable => "image_unreachable",
            Reason::DidNotStart => "did_not_start",
            Reason::NoAnswer => "no_answer",
            Reason::StepsByHand => "steps_by_hand",
            Reason::NeverBack => "never_back",
            Reason::UpdateRunning => "update_running",
            Reason::LocalServersUnreachable => "local_servers_unreachable",
            Reason::LocalServersNotInEffect => "local_servers_not_in_effect",
            Reason::Cancelled => "cancelled",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Failure {
    pub code: Code,
    pub message: String,
    pub hint: Option<String>,
    pub request_id: Option<String>,
    pub param: Option<String>,
    pub reason: Option<Reason>,
    pub details: Value,
}

pub type Outcome<T> = Result<T, Failure>;

impl Failure {
    pub fn new(code: Code, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
            hint: None,
            request_id: None,
            param: None,
            reason: None,
            details: Value::Null,
        }
    }

    pub fn because(mut self, reason: Reason) -> Failure {
        self.reason = Some(reason);
        self
    }

    pub fn details(mut self, details: Value) -> Failure {
        self.details = details;
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Failure {
        self.hint = Some(hint.into());
        self
    }

    pub fn failed(message: impl Into<String>) -> Failure {
        Failure::new(Code::Failed, message)
    }

    pub fn usage(message: impl Into<String>) -> Failure {
        Failure::new(Code::Usage, message)
    }

    pub fn file(path: &std::path::Path, e: &std::io::Error) -> Failure {
        let path = path.display();
        Failure::failed(tr!(
            "Can't use {path}: {e}",
            "{path} lässt sich nicht verwenden: {e}",
            "无法使用 {path}：{e}"
        ))
        .hint(tr!(
            "Check that the folder exists and that you may write to it.",
            "Prüfen Sie, ob der Ordner existiert und Sie darin schreiben dürfen.",
            "请检查该文件夹是否存在以及您是否有写入权限。"
        ))
    }

    // A file the person named for kaeso to read; `file` is for one kaeso keeps.
    pub fn unreadable(path: &std::path::Path, e: &std::io::Error) -> Failure {
        let path = path.display();
        Failure::usage(tr!(
            "Can't read {path}: {e}",
            "{path} lässt sich nicht lesen: {e}",
            "无法读取 {path}：{e}"
        ))
        .hint(tr!(
            "Check the path, and that the file is text you may read.",
            "Prüfen Sie den Pfad und ob die Datei Text ist, den Sie lesen dürfen.",
            "请检查路径，并确认该文件是您有权读取的文本文件。"
        ))
    }

    pub fn to_json(&self) -> Value {
        json!({
            "error": {
                "code": self.code.name(),
                "exit_code": self.code.exit(),
                "message": self.message,
                "hint": self.hint,
                "request_id": self.request_id,
            }
        })
    }

    pub fn to_event(&self) -> Value {
        json!({
            "event": "failed",
            "error": {
                "code": self.code.name(),
                "exit_code": self.code.exit(),
                "message": self.message,
                "hint": self.hint,
                "request_id": self.request_id,
                "reason": self.reason.map(Reason::name),
                "details": self.details,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_has_its_own_exit_status_and_name() {
        let exits: std::collections::BTreeSet<u8> = Code::ALL.iter().map(|c| c.exit()).collect();
        let names: std::collections::BTreeSet<&str> = Code::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(exits.len(), Code::ALL.len());
        assert_eq!(names.len(), Code::ALL.len());
        assert!(!exits.contains(&0));
    }

    #[test]
    fn a_failure_as_json_names_code_exit_status_message_and_hint() {
        let f = Failure::new(Code::NotFound, "No such project.").hint("List them first.");
        assert_eq!(
            f.to_json(),
            json!({ "error": {
                "code": "not_found", "exit_code": 6, "message": "No such project.",
                "hint": "List them first.", "request_id": null,
            }})
        );
    }
}

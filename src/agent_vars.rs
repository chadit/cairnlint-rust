/// A non-empty value in any of these turns on agent mode. The list is the one
/// `DetectAgentCaller` reads in the Go cairnlint, so both tools agree on who is
/// an agent. `CAIRNLINT_AGENT` is the explicit switch for a tool that sets none
/// of the others, and `cargo dylint` gives a library no flag of its own.
const AGENT_VARS: [&str; 14] = [
    "AI_AGENT",
    "AGENT",
    "CLAUDECODE",
    "CODEX_SANDBOX",
    "CODEX_THREAD_ID",
    "GEMINI_CLI",
    "CURSOR_AGENT",
    "QWEN_CODE",
    "GOOSE_TERMINAL",
    "CLINE_ACTIVE",
    "AUGMENT_AGENT",
    "TRAE_AI_SHELL_ID",
    "OPENCODE_CLIENT",
    "CAIRNLINT_AGENT",
];

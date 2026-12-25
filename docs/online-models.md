# Online models

The Assistant can use a model of Codex (with a ChatGPT plan) or Antigravity (with a Google account), if the app is on this Mac and the person is signed in to it. Nothing is connected at first, and the model on this Mac stays the default.

Related: [assistant](assistant.md), [security](security.md), [model management](model-management.md).

## What a person decides

| Decision | At first | What it allows |
|---|---|---|
| Connect an app, in Settings › AI apps or AI Models | Off | Its first model answers and writes summaries. A dialog says before what is sent, and to whom |
| The Assistant's model | On this Mac | Questions, and the parts of meetings, notes and names needed to answer |
| Write summaries and titles with it | On after connecting, as the dialog says | The words of every new meeting. Ends when a model of another app is chosen |

- **Dictated and selected text stays on this Mac**, whatever is chosen (`crates/engine/src/writer/chosen.rs`).
- **No model steps in for another.** If an online model fails, the answer says so. A local one is never replaced by an online one, or the other way round.
- **Block internet access** in Settings also stops these models.
- Sound is never sent.

## How it works

`crates/online` starts the maker's own unchanged program and speaks to it in lines of JSON. The program signs in by itself; no password or token passes through Meeting Desk. The engine sees an ordinary `TextProvider`.

- **A private folder.** Each program starts in a new empty folder that only this user can open, with an almost empty environment, so that no API key in it is used. The folder is removed when the program ends, and after a crash at the next start of the app.
- **Codex** runs as `codex app-server`. Each question is a thread that Codex does not save. Its tools, web search and the person's own MCP servers are off, and it has a read-only sandbox. Every wish it sends back is refused. Only a ChatGPT plan is accepted, not an API key, which would cost money for each question.
- **Antigravity** runs as `agy -p`, one program for each question. It cannot be started without tools, so a hook refuses each one and its sandbox is on. Its own files, which hold the conversation, are in the private folder. Its setting for sharing usage data is off there.
- **A tool ends the answer.** If either app begins to use one all the same, it is ended and the person is told.
- **At most 48,000 tokens** go out with one request, by a careful estimate.
- An online model is told the form of an answer that a program reads. It cannot be held to it as a local one is, so every such answer is checked as always.

## Limits

- What OpenAI and Google do with the text follows from the person's agreement with them. Google may use it to improve its products, and people there may read it.
- The apps are found in their usual places. That a program there is the maker's is not checked.
- A question may take several requests, which count towards the person's allowance.
- Claude Code is not offered. Anthropic does not let other products use the sign-in of a Claude plan. Claude can read the meetings the other way round, see [AI apps](ai-apps.md).

## Tests

`crates/online/src/tests.rs` uses small scripts in place of the programs, so nothing is sent. `cargo run -p md-online --example apps` lists the real apps and their models, without asking a model anything. `cargo run -p md-online --example ask` sends one made-up question to each of them, which counts towards the allowance.

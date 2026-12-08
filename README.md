<h1 align="center">☾ sleepytoken</h1>

<p align="center"><b>You sleep. Your agents don't.</b><br>
Your usage window resets at 3am with 40% still unused. sleepytoken spends it: before you go to bed it reads your own notes and agent sessions,<br>
picks the ideas you never got to, and every coding agent you have works on them until its limit runs out. It never asks you a question.</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS%20·%20Linux%20·%20Windows-native-2563EB" alt="Native binaries for macOS, Linux and Windows">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-555" alt="MIT license"></a>
  <a href="https://crates.io/crates/sleepytoken"><img src="https://img.shields.io/crates/v/sleepytoken?color=8B5CF6&label=crates.io" alt="crates.io version"></a>
  <a href="https://www.npmjs.com/package/sleepytoken"><img src="https://img.shields.io/npm/v/sleepytoken?color=8B5CF6&label=npm" alt="npm version"></a>
  <a href="https://github.com/erkamyaman/sleepytoken"><img src="https://img.shields.io/github/stars/erkamyaman/sleepytoken?style=social" alt="GitHub stars"></a>
</p>

<p align="center"><b><a href="#quick-start">Install</a></b> · <a href="https://github.com/erkamyaman/sleepytoken/releases">Releases</a> · <a href="#works-with">Agents</a> · <a href="#where-the-ideas-come-from">Idea sources</a> · <a href="#safety">Safety</a><br>
Made in Türkiye 🇹🇷 by <a href="https://github.com/erkamyaman">erKam Yaman</a> · <a href="https://github.com/sponsors/erkamyaman">❤️ Sponsor me</a></p>

<p align="center">
  <img src="docs/assets/night.gif" alt="An example night: three agents grill ideas into specs, Codex and Claude hit their limits, their work is saved and another agent takes over, they come back when their windows reset, and the morning report lists three finished tasks." width="820">
  <br>
  <sub>An example night (<code>docs/demo-night</code>), played back with <code>sleepytoken replay</code>.</sub>
</p>

<table>
  <tr>
    <td width="25%" valign="top">
      <b>Mine</b><br>
      Reads your Claude, Codex, Gemini and other agent sessions, your notes, TODO comments and issues, and ranks the ideas you keep coming back to.
    </td>
    <td width="25%" valign="top">
      <b>Pick</b><br>
      An agent reads the ranked ideas and picks tonight's work: unfinished, worth doing, and doable alone in a few hours.
    </td>
    <td width="25%" valign="top">
      <b>Grill</b><br>
      Each idea is grilled one decision at a time, and the agent answers every question itself from your own notes. The result is a <code>SPEC.md</code>.
    </td>
    <td width="25%" valign="top">
      <b>Build</b><br>
      Every agent works in parallel. When one hits its limit, the next takes the task over from <code>NOTES.md</code>. When a window resets, that agent comes back.
    </td>
  </tr>
</table>

**Your subscriptions reset whether you used them or not.** Claude Pro and Max, ChatGPT Plus and Pro
(Codex), Gemini, Grok, Cursor and Copilot all give you a window of usage, and whatever is left when it
resets is gone. sleepytoken turns that leftover into work: projects you mentioned and never started,
research you said you would do later, fixes in your own repositories on a branch of their own. It
runs the agents you already have, with the logins you already have, so it costs nothing on top of
what you pay (as long as paid overage is off). In the morning there is one report: what it picked and why, what got done, and where
each result is.

A night looks like this (example):

```text
☾ sleepytoken v0.1.0
until Wed 07:30 · results in ~/sleepytoken/2026-12-08
  claude   ············ no usage report · runs until claude says stop
  codex    ███████░░░░░  56% left · resets 01:40 · week 93% left
  gemini   ············ no usage report · runs until gemini says stop
▸ read 4 sources (claude sessions, markdown notes, TODO comments, GitHub issues) · 529 snippets → 60 ideas
▸ claude is reading the ideas and choosing tonight's work
✓ picked grok-adapter · build · came up in 3 sessions and your ideas.md this week
✓ picked usage-limits-research · research · you said "look into this later" twice
23:41 claude   ▸ grilling grok-adapter
23:52 claude   ✓ SPEC.md grok-adapter
02:14 claude   ☾ hit its limit · back at 03:00 · grok-adapter goes back in the queue
02:14 claude   ⤓ saved grok-adapter · 6 files changed, 241 insertions(+)
02:14 codex    → takes over grok-adapter
03:00 claude   ☀ window reset, back to work
05:12 codex    ✓ DONE grok-adapter
05:12 codex    ⤓ saved grok-adapter · 14 files changed, 612 insertions(+)

☀ good morning 2 done, 1 in progress, 14 runs, 3 limits hit · ~/sleepytoken/2026-12-08/REPORT.md
```

> [!WARNING]
> sleepytoken runs coding agents unattended, with permission to edit files and run commands in the
> folder of each task. It tells them never to push, publish, deploy, send messages or spend money,
> blocks `git push` and publishing where the agent supports it, and keeps each task in its own folder
> or git worktree. That is a fence, not a sandbox: run it on a machine where an agent with shell
> access is acceptable, and read your provider's terms on automated use of a subscription.

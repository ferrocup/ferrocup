# The editor

The Ferrocup extension for VS Code formats Java files with the same `ferr`, and the same
`ferrocup.toml`, as the command line. It also shows mistakes in `ferrocup.toml` as you type.

## Install the extension

Search for **Ferrocup** in the Extensions view, and check that its identifier is
`ferrocup.ferrocup`. It is in the VS Code Marketplace and in the Open VSX Registry. It needs VS Code
1.150 or later.

You can also download the `.vsix` file from a
[release](https://github.com/ferrocup/ferrocup/releases), and choose **Install from VSIX...** in the
menu of the Extensions view.

In a remote window, such as one over SSH or in a container, the extension and `ferr` run on the
machine that holds the files.

## Set up a project

The project needs a [`ferrocup.toml`](configuration.md). Open the project's folder, and run
**Ferrocup: Create ferrocup.toml** from the Command Palette. Pick the version of Java that the code
is written in.

The new file has the two required lines, `ferrocup-version` and `java-version`. It names the version
of Ferrocup that the extension has, or that of your own `ferr` if you set `ferrocup.path`. A
`ferrocup.toml` that is there already is opened, and never replaced.

## Format a file

**Format Document** formats the open Java file. To make Ferrocup the formatter for Java, and format
each time you save, add this to your `settings.json`:

```json
{
  "[java]": {
    "editor.defaultFormatter": "ferrocup.ferrocup",
    "editor.formatOnSave": true
  }
}
```

Every formatting setting comes from the project's `ferrocup.toml`, and the extension has none of its
own.

- **A file with a syntax error is left as it is.** Ferrocup does not mark the error in the text. The
  log has it.
- **A file that `ferr fmt` would skip is not formatted,** such as one that a `.gitignore` file
  ignores.
- **The file gets the line ending that `ferrocup.toml` sets.** The one exception is
  `line-ending = "cr"`, which VS Code can't write: the file then keeps the line ending it has.

## Format a whole project

Open a Java file of the project, and run **Ferrocup: Format Project** from the Command Palette.

1. If files of the project have unsaved changes, it asks to save them.
2. It counts the files that would change, and changes none yet.
3. It says how many there are and in which folder, and asks whether to format them.

Commit your work first. Undo in the editor does not bring the old text of every file back.

- **It formats the files that [`ferr fmt`](command-line.md#ferr-fmt) formats** in that folder. A
  file with a syntax error is left as it is, and **Ferrocup: Show Log** has the reason.
- **If the file is in more than one project,** because a folder above it has a `ferrocup.toml` too,
  you pick one. Formatting the outer project also formats the inner one, unless the inner one names
  another version of Ferrocup. Run the command for that one as well.
- **You can cancel it.** The files that were formatted by then stay formatted, and the others keep
  their text. On Windows you can cancel it only while it counts.
- **If you close the window while it writes files,** Ferrocup finishes the file in hand and stops,
  on Linux and macOS. On Windows it goes on and formats the rest.

## Format a selection

**Format Selection** formats each statement and declaration that the selection touches, and changes
nothing outside them. It gives the same result as
[`ferr fmt --lines`](command-line.md#format-some-lines-of-a-file) does for those lines.

- **[Format the whole project](#format-a-whole-project) once first.** What you select gets the
  indentation that `ferrocup.toml` sets, so it looks out of place in a file that is indented in
  another way.
- **The file must have no syntax error,** also outside the selection.
- **The file keeps the line ending it has.** Only Format Document changes it.

## How the extension gets ferr

The extension does not contain `ferr`, and does not look for one that you installed. It reads the
version from the project's `ferrocup.toml`, and runs that version.

1. If that version is not on your machine, the extension offers to download it from Ferrocup's
   releases on GitHub. Nothing is downloaded before you agree.
2. It checks the signature of the download. A file that is not a release of Ferrocup is deleted and
   never run.
3. It checks the installed copy again each time before it starts it.

Projects with different versions can be open in one window. Each file is formatted by the version
its own project names.

The offer has three answers:

| Answer              | What happens                                                             |
| ------------------- | ------------------------------------------------------------------------ |
| **Download**        | This version is downloaded                                               |
| **Always Download** | This version is downloaded, and later ones are downloaded without asking |
| **Not Now**         | Nothing is downloaded. The offer comes again once you reload the window  |

Downloads go through the proxy that VS Code is set to use.

### Where copies are kept

| System  | Folder                                                                  |
| ------- | ----------------------------------------------------------------------- |
| Linux   | `$XDG_CACHE_HOME/ferrocup`, or `~/.cache/ferrocup` when that is not set |
| macOS   | `~/Library/Caches/ferrocup`                                             |
| Windows | `%LOCALAPPDATA%\ferrocup`                                               |

You can delete the folder at any time while VS Code is closed. The extension offers the download
again when it needs a version.

## Settings

All three are read from your own settings only. A value in the settings of a workspace or a folder
is ignored, so a project that you open can't choose which program runs on your machine.

### ferrocup.path

The path of a `ferr` of your own. Use it when you built `ferr` yourself, or when the machine can't
download from GitHub.

- **Value:** an absolute path to the program. On Windows it ends in `.exe`.
- **Default:** empty, which runs the version that each project names.

This `ferr` then serves every project, nothing is downloaded, and its signature is not checked. It
still refuses a project whose `ferrocup.toml` names another version.

### ferrocup.download

What to do when the version that a project names is not installed. It has no effect while
`ferrocup.path` is set.

- **Value:** `"ask"` offers the download, `"always"` downloads without asking, and `"never"`
  downloads nothing.
- **Default:** `"ask"`

### ferrocup.workers

How many workers `ferr` starts, which limits how much it does at the same time.

- **Value:** a whole number. `0` is as many as the system can run at once.
- **Default:** not set, which means the same as `0`.

## Commands

Open the Command Palette and type `Ferrocup`:

| Command                                   | What it does                                                                        |
| ----------------------------------------- | ----------------------------------------------------------------------------------- |
| **Ferrocup: Create ferrocup.toml**        | Creates the file with the two required lines, after it asks for the version of Java |
| **Ferrocup: Format Project**              | Formats every Java file of a project, after it says how many would change           |
| **Ferrocup: Restart Server**              | Stops `ferr`, reads the settings and versions again, and starts it afresh           |
| **Ferrocup: Show Log**                    | Opens the log, which says which `ferr` runs and why a file was not changed          |
| **Ferrocup: Show Settings for This File** | Shows the settings that apply to the open file, and whether something leaves it out |

### See the settings for a file

**Ferrocup: Show Settings for This File** opens a tab that you can't edit, with every setting that
applies to the open file. It is what [`ferr config`](command-line.md#ferr-config) prints. The first
lines say which `ferrocup.toml` the settings come from, and what leaves the file out, if anything
does.

The tab shows what is saved in `ferrocup.toml`, and not what you are typing there. With no file
open, you see the settings of the project's folder.

## When something goes wrong

Start with **Ferrocup: Show Log**. These are the messages you are most likely to see:

| The message says                                                                                            | What to do                                                                                                                                                                        |
| ----------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| No `ferrocup.toml` applies to the files                                                                     | Choose **Create ferrocup.toml** in the message, or [write one](getting-started.md#create-ferrocuptoml) in the top folder of the project                                           |
| Ferrocup can't read which version to use                                                                    | Write the line as in `ferrocup-version = "0.0.1"`, on a line of its own above the first table                                                                                     |
| The version is not installed                                                                                | Choose **Download** in the offer. After **Not Now**, reload the window, or set `ferrocup.download` to `"always"`. If that setting is `"never"`, change it, or set `ferrocup.path` |
| The version could not be downloaded                                                                         | Check that the version exists and that the machine reaches GitHub, then run **Ferrocup: Restart Server**. Or set `ferrocup.path`                                                  |
| What was downloaded is not a release of Ferrocup                                                            | Nothing was run. Try once more. If it happens again, something between you and GitHub changes the file                                                                            |
| The installed copy is not the one that was released                                                         | It was not started. The extension moves it away and gets the version again. If it can't be moved, close what uses its folder, then run **Ferrocup: Restart Server**               |
| Ferrocup is not released for this kind of machine                                                           | Build `ferr` yourself, and set `ferrocup.path` to it                                                                                                                              |
| `ferrocup.path` must be an absolute path, or no file is there, or `ferrocup.workers` must be a whole number | Correct the setting. **Open Setting** takes you to it                                                                                                                             |
| `ferr` cannot be run, or did not answer as `ferr lsp` does                                                  | The log has the reason. If you set `ferrocup.path`, name a `ferr` that is built for this machine                                                                                  |
| This build of the extension carries no key                                                                  | It can check no download, so it runs none. Set `ferrocup.path` to a `ferr` of your own                                                                                            |
| A file can't be read, or a download could not be installed                                                  | The message names the file or the folder. Check that you may read and write there, then run **Ferrocup: Restart Server**                                                          |
| The extension can't use this `ferr`, which speaks another version of Ferrocup's protocol                    | Update the extension, or change `ferrocup-version` in the project                                                                                                                 |
| The server keeps stopping                                                                                   | It stopped five times in three minutes. Read the log, then run **Ferrocup: Restart Server**                                                                                       |

If Format Document does nothing and no message appears, run **Ferrocup: Show Settings for This
File**. It shows what [`ferr config`](command-line.md#ferr-config) prints for the file, which says
whether something leaves the file out.

# Ferrocup for VS Code

Formats Java files with [Ferrocup](https://github.com/ferrocup/ferrocup), in the style of the Google
Java Style Guide. It needs no Java installation.

- **Format Document and format on save** give the same result as `ferr fmt` on the command line.
- **Format Selection** formats the statements and declarations that the selection touches, and
  nothing else.
- **Format Project,** in the Command Palette, formats a whole project, after it says how many files
  would change.
- **Each project names its version** of Ferrocup in `ferrocup.toml`, so everyone formats alike.
- **Mistakes in `ferrocup.toml`** show as you type.
- **Show Settings for This File,** in the Command Palette, shows what applies to a file and what
  leaves it out.

## Start

1. Open your project's folder, and run **Ferrocup: Create ferrocup.toml** from the Command Palette.
   It asks for the version of Java, and writes a file with the two lines that a project needs:

   ```toml
   ferrocup-version = "0.0.1"
   java-version = 21
   ```

2. Add this to your `settings.json`:

   ```json
   {
     "[java]": {
       "editor.defaultFormatter": "ferrocup.ferrocup",
       "editor.formatOnSave": true
     }
   }
   ```

3. Open a Java file. The extension offers to download that version of Ferrocup. Choose **Download**.

## What it downloads

The extension contains no `ferr`. It downloads the version that a project names from
[Ferrocup's releases on GitHub](https://github.com/ferrocup/ferrocup/releases), and asks first. It
checks the signature of each download, and never runs a file that is not a release of Ferrocup.

The extension's own version does not decide which `ferr` runs: your project's `ferrocup-version`
does.

To use a `ferr` of your own instead, set `ferrocup.path`.

## Settings

| Setting             | What it sets                                                             | Default |
| ------------------- | ------------------------------------------------------------------------ | ------- |
| `ferrocup.path`     | The absolute path of a `ferr` of your own                                | Not set |
| `ferrocup.download` | Whether a missing version is downloaded: `ask`, `always` or `never`      | `ask`   |
| `ferrocup.workers`  | How many workers `ferr` starts, or `0` for as many as the system can run | Not set |

Only your own settings can set them, and not a workspace. Formatting is set in `ferrocup.toml`.

## Learn more

[The user guide](https://github.com/ferrocup/ferrocup/blob/v0.0.1/docs/guide/README.md) covers
[every key of `ferrocup.toml`](https://github.com/ferrocup/ferrocup/blob/v0.0.1/docs/guide/configuration.md)
and
[what to do when something goes wrong](https://github.com/ferrocup/ferrocup/blob/v0.0.1/docs/guide/editor.md#when-something-goes-wrong).

Ferrocup does not lint yet.

## License

The MIT license or the Apache License 2.0, at your choice.

# Getting started

This page takes you from nothing to a formatted project. If you only want Ferrocup in VS Code, start
at [Create ferrocup.toml](#create-ferrocuptoml): the extension can download `ferr` for you.

## Choose a file

Each [release](https://github.com/ferrocup/ferrocup/releases) has one archive for each kind of
system:

| System                           | Name                         | File                                           |
| -------------------------------- | ---------------------------- | ---------------------------------------------- |
| Linux, x86-64                    | `x86_64-unknown-linux-gnu`   | `ferr-0.0.1-x86_64-unknown-linux-gnu.tar.gz`   |
| Linux, ARM64                     | `aarch64-unknown-linux-gnu`  | `ferr-0.0.1-aarch64-unknown-linux-gnu.tar.gz`  |
| Alpine or an older Linux, x86-64 | `x86_64-unknown-linux-musl`  | `ferr-0.0.1-x86_64-unknown-linux-musl.tar.gz`  |
| Alpine or an older Linux, ARM64  | `aarch64-unknown-linux-musl` | `ferr-0.0.1-aarch64-unknown-linux-musl.tar.gz` |
| macOS, Apple silicon             | `aarch64-apple-darwin`       | `ferr-0.0.1-aarch64-apple-darwin.tar.gz`       |
| macOS, Intel                     | `x86_64-apple-darwin`        | `ferr-0.0.1-x86_64-apple-darwin.tar.gz`        |
| Windows, x86-64                  | `x86_64-pc-windows-msvc`     | `ferr-0.0.1-x86_64-pc-windows-msvc.zip`        |
| Windows, ARM64                   | `aarch64-pc-windows-msvc`    | `ferr-0.0.1-aarch64-pc-windows-msvc.zip`       |

On Linux, the `gnu` build needs glibc 2.28 or later and the library `libgcc_s`. Most systems have
both, but a bare container image may lack `libgcc_s`. The `musl` build needs neither, and runs on
any Linux. If you are not sure, take the `musl` build.

## Install on Linux or macOS

Set `target` to the name of your system from the table, then download the archive and the list of
checksums:

```sh
version=0.0.1
target=x86_64-unknown-linux-gnu
release=https://github.com/ferrocup/ferrocup/releases/download/v$version

curl --fail --location --remote-name "$release/ferr-$version-$target.tar.gz"
curl --fail --location --remote-name "$release/SHA256SUMS"
```

On Alpine, `apk add curl` installs `curl` if it is missing.

Check the archive. The answer must end with `OK`. On Linux:

```sh
grep " ferr-$version-$target.tar.gz" SHA256SUMS | sha256sum -c
```

On macOS:

```sh
grep " ferr-$version-$target.tar.gz" SHA256SUMS | shasum --algorithm 256 --check
```

Unpack it into a new folder, and move `ferr` to a folder that your shell searches:

```sh
mkdir "ferr-$version"
tar -xzf "ferr-$version-$target.tar.gz" -C "ferr-$version"
mkdir -p ~/.local/bin
mv "ferr-$version/ferr" ~/.local/bin/
```

If the shell does not find `ferr` afterwards, add `~/.local/bin` to `PATH` in your shell's
configuration.

On macOS, download with `curl` as shown. macOS may refuse to run a program that a browser
downloaded. If it does, remove the mark that the browser left:

```sh
xattr -d com.apple.quarantine ~/.local/bin/ferr
```

## Install on Windows

In PowerShell, set `$target` to the name of your system from the table, then download the archive
and the list of checksums:

```powershell
$version = "0.0.1"
$target = "x86_64-pc-windows-msvc"
$release = "https://github.com/ferrocup/ferrocup/releases/download/v$version"

Invoke-WebRequest "$release/ferr-$version-$target.zip" -OutFile "ferr-$version-$target.zip"
Invoke-WebRequest "$release/SHA256SUMS" -OutFile SHA256SUMS
```

Check the archive. The answer must be `True`:

```powershell
$expected = ((Select-String " ferr-$version-$target.zip" SHA256SUMS).Line -split " ")[0]
(Get-FileHash "ferr-$version-$target.zip" -Algorithm SHA256).Hash -eq $expected
```

If you downloaded the archive with a browser, Windows may warn you when you start `ferr`. Remove the
mark that the browser left before you unpack the archive:

```powershell
Unblock-File "ferr-$version-$target.zip"
```

Unpack it into a folder of its own. `-Force` replaces the files of an earlier version, so close what
runs `ferr` first, such as VS Code if you set `ferrocup.path`:

```powershell
$folder = "$env:LOCALAPPDATA\Programs\ferr"
Expand-Archive "ferr-$version-$target.zip" -DestinationPath $folder -Force
$folder
```

The last line prints the folder. The first time you install `ferr`, add it to your `Path`:

1. Search for **environment variables** in the Start menu, and open **Edit environment variables for
   your account**.
2. In the upper list, select **Path** and choose **Edit**. If there is no **Path**, choose **New**
   and name it `Path`.
3. Choose **New**, and paste the folder.
4. Choose **OK** in each window.

Open a new terminal, so that it sees the new `Path`.

## Check where a download came from

This step is optional. The checksum shows that the file arrived whole. With
[GitHub's command-line tool](https://cli.github.com/) you can also check that Ferrocup's release job
made it:

```sh
gh attestation verify "ferr-$version-$target.tar.gz" \
  --repo ferrocup/ferrocup \
  --signer-workflow ferrocup/ferrocup/.github/workflows/release.yml
```

On Windows, name the `.zip` file, and write the command on one line.

## Check the installation

```console
$ ferr --version
ferr 0.0.1
```

## Create ferrocup.toml

Ferrocup reads its settings from a file named `ferrocup.toml`. Put it in the top folder of your
project. Two lines are required: the version of Ferrocup that the project uses, and the version of
Java that its code is written in.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`ferr config` shows the settings that apply, with the defaults of those you did not set:

```console
$ ferr config
# path = "."
# settings-from = "ferrocup.toml"
# left-out = false

java-version = 21
include = ["*.java"] # default
exclude = [] # default
ferrocup-version = "0.0.1"

[formatter]
indent-width = 2 # default
line-width = 100 # default
line-ending = "lf" # default
sort-imports = true # default
remove-unused-imports = true # default
reorder-modifiers = true # default
reflow-long-strings = true # default
format-doc-comments = true # default
remove-redundant-semicolons = true # default
remove-empty-annotation-parentheses = true # default
remove-lambda-parameter-parentheses = true # default
sort-module-directives = true # default
add-braces = true # default
uppercase-long-suffix = true # default
sort-doc-tags = true # default
off-marker = "@formatter:off" # default
on-marker = "@formatter:on" # default
```

[Configuration](configuration.md) has every key.

Everyone who works on the project, and its CI, then uses the same version of Ferrocup. Another
version of `ferr` refuses to format the project.

## Format a project

Commit your work first, so that you can see what the formatter changed.

Here is a project with one file:

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`src/app/Greeter.java`:

```java
package app;
import java.util.List;
import java.util.ArrayList;
class Greeter {
    private final List<String> names=new ArrayList<>();
    void add(String name){names.add(name);}
    String greeting(){
        return "Hello, "+String.join(", ",names)+"!";
    }
}
```

`ferr fmt` formats every Java file in the current folder and the folders below it:

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`src/app/Greeter.java` afterwards:

```java
package app;

import java.util.ArrayList;
import java.util.List;

class Greeter {
  private final List<String> names = new ArrayList<>();

  void add(String name) {
    names.add(name);
  }

  String greeting() {
    return "Hello, " + String.join(", ", names) + "!";
  }
}
```

`ferr` skips the files that a `.gitignore` file ignores.

## Check formatting in CI

With `--check`, `ferr fmt` writes nothing. It lists the files that are not formatted, and exits with
2 if there are any, so the CI job fails.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`src/Main.java`:

```java
class Main{}
```

<!-- example: exits 2 -->

```console
$ ferr fmt --check
src/Main.java
1 file would change, 0 already formatted, 0 reported
```

[The command line](command-line.md#exit-codes-of-ferr-fmt) has the other exit codes.

## Format on save in VS Code

1. Install the extension **Ferrocup** from the Extensions view.
2. Make it the formatter for Java, and turn on format on save, in your `settings.json`:

   ```json
   {
     "[java]": {
       "editor.defaultFormatter": "ferrocup.ferrocup",
       "editor.formatOnSave": true
     }
   }
   ```

3. Open a Java file of a project that has a `ferrocup.toml`. The extension offers to download the
   version of `ferr` that the project names. Choose **Download**.

[The editor](editor.md) has the extension's settings, and what to do when something goes wrong.

# Desktop launcher

`nabs-launcher` opens Not Another Business System like any other program: it remembers the server
of the company and opens it in the browser with one click. The application itself keeps running in
the browser. The launcher needs no Docker and no administrator rights, stores no passwords
and sends no usage data.

On the first start it offers three choices: install a new server, connect to an existing
server, or try the [demo](https://demo.notbs.org). It speaks English and German.

## Connect

Enter the address you would open in the browser. The launcher checks that Not Another Business
System answers there under a certificate for exactly this address.

A server installed by `nabsctl` has a certificate from its own local authority
(`.nabs/stack/tls/ca.pem`), which no computer knows at first. The launcher then shows a **security code**,
the start of that certificate's SHA-256 fingerprint, and connects only after you confirmed that it
matches the code on the server. There you can read it with

```sh
openssl x509 -in .nabs/stack/tls/ca.pem -outform DER | sha256sum | cut -c1-20
```

From then on the launcher trusts this authority for this server only. **Prepare the browser** adds
it to the browsers of your account as an authority for websites: on Windows to the account's
certificate store, on Linux to Chromium and Firefox with `certutil` (package `libnss3-tools`).
After `nabsctl renew-certificates` the code is different and the launcher asks again.

## Files

Settings and compared certificates are in `~/.config/nabs-launcher` (Linux) or
`%APPDATA%\nabs-launcher\config` (Windows). Delete that folder to forget everything; servers and their
data stay untouched.

## Build

`cargo build --release -p nabs-launcher`. On Linux the program needs OpenGL and, under X11, `libxkbcommon-x11`, which
desktop distributions bring along.

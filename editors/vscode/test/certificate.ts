// A certificate for this machine's loopback address that a test makes for itself, because Node can
// read one but not make one. RFC 5280, section 4.1, gives its form.

import { generateKeyPairSync, sign } from "node:crypto";

/** One value in DER: its tag, its length and its content. */
function der(tag: number, ...content: readonly Uint8Array[]): Buffer {
  const all = Buffer.concat(content);
  const size = all.length;
  // The shortest form of the length, as DER asks for.
  const length =
    size < 0x80 ? [size] : size < 0x100 ? [0x81, size] : [0x82, size >> 8, size & 0xff];
  return Buffer.concat([Buffer.from([tag, ...length]), all]);
}

const hex = (text: string): Buffer => Buffer.from(text, "hex");
const sequence = (...content: readonly Uint8Array[]): Buffer => der(0x30, ...content);

/** A certificate that signs itself, and its private key, both in PEM. */
export function certificate(): { readonly cert: string; readonly key: string } {
  const { publicKey, privateKey } = generateKeyPairSync("ec", { namedCurve: "prime256v1" });
  // ecdsa-with-SHA256.
  const algorithm = sequence(hex("06082a8648ce3d040302"));
  // One common name, "test".
  const name = sequence(der(0x31, sequence(hex("0603550403"), der(0x0c, Buffer.from("test")))));
  const time = (days: number): Buffer => {
    const text = new Date(Date.now() + days * 86_400_000).toISOString().replace(/[-:T]|\.\d+/g, "");
    return der(0x18, Buffer.from(text));
  };
  // The address 127.0.0.1, as a subjectAltName.
  const address = sequence(hex("0603551d11"), der(0x04, sequence(hex("87047f000001"))));
  const body = sequence(
    der(0xa0, hex("020102")),
    hex("020101"),
    algorithm,
    name,
    sequence(time(-1), time(1)),
    name,
    publicKey.export({ type: "spki", format: "der" }),
    der(0xa3, sequence(address)),
  );
  const signature = sign("sha256", body, privateKey);
  const whole = sequence(body, algorithm, der(0x03, hex("00"), signature));
  const lines = whole.toString("base64").replace(/.{64}/g, "$&\n");
  return {
    cert: `-----BEGIN CERTIFICATE-----\n${lines}\n-----END CERTIFICATE-----\n`,
    key: privateKey.export({ type: "pkcs8", format: "pem" }).toString(),
  };
}

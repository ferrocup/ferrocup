// The public keys that a build of `ferr` is checked against.
//
// A package that ships carries exactly these. Nothing reads them from a setting or from the
// environment, and a test makes its own.

/**
 * The key in use and the next one, each an X.509 `SubjectPublicKeyInfo` in PEM. The maintainer
 * supplies them. Until then the list is empty, and no build can pass the check.
 */
export const RELEASE_KEYS: readonly string[] = [];

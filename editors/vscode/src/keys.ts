// The public keys that a build of `ferr` is checked against.
//
// A package that ships carries exactly these. Nothing reads them from a setting or from the
// environment, and a test makes its own.

/** The key that the release job signs with. */
const IN_USE = `-----BEGIN PUBLIC KEY-----
MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAEP3wu1Wb+RgoZlCp1TyIa6AXV+KZ5L1a5
lDY0DAmMnwE15cTmxKlxnu7yKzDCulBl2dV/Q5BjN/FihArjEqCrTKI0EE/l+tTU
X1OGPvBlg6E/4rzYe+RyyjaHK/weC6Te
-----END PUBLIC KEY-----
`;

/** The key that signs once the one in use is given up. */
const NEXT = `-----BEGIN PUBLIC KEY-----
MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAE9Ui/4DuN+THVi5J7w/4Ou9zngwNKJ1BY
V13BDa8M8nVwvfBkDmGB7DsnNiDwdiV0gRXA3rT3k+HIIpiluLhxYZjDgQilwczv
/ilZbwDGm09O/iayH0bJMS8pwltOABM4
-----END PUBLIC KEY-----
`;

/**
 * The key in use and the next one, each an X.509 `SubjectPublicKeyInfo` in PEM. The maintainer made
 * both pairs, and supplies the public halves.
 */
export const RELEASE_KEYS: readonly string[] = [IN_USE, NEXT];

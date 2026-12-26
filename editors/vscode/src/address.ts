// Where a release of Ferrocup is downloaded from. A package that ships carries exactly this: nothing
// reads an address from a setting, from the environment or from a project.

/** The address of the folder that holds a folder for each release, named by its tag. */
export const RELEASES = "https://github.com/ferrocup/ferrocup/releases/download";

/**
 * Whether a request may go to an address, the first one or one that a redirect names. Where a
 * redirect leads is not limited any further: the signature decides what runs, not the address.
 */
export function isAllowed(address: URL): boolean {
  return address.protocol === "https:";
}

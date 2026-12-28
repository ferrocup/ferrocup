class CommentBeforeAResult {
  <T> @B /* c */ int d() {
    return 1;
  }

  <T> @B /* c */ @E int f() {
    return 1;
  }

  <T> /* c */ @B /* g */ int h() {
    return 1;
  }
}

enum CoverOrigin { file, library, source, none }

class OwnCover {
  const OwnCover({
    this.version,
    this.yours = false,
    this.editable = false,
    this.origin = CoverOrigin.file,
    this.from,
  });
  final String? version, from;
  final bool yours, editable;
  final CoverOrigin origin;

  bool get chosen => version != null;
}

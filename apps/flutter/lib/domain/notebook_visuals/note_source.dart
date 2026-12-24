enum NoteOrigin { highlighted, said, asked, wrote, book }

class NoteSource {
  const NoteSource(this.id, this.origin, {this.chapter});
  final String id;
  final NoteOrigin origin;
  final int? chapter;

  @override
  bool operator ==(Object other) =>
      other is NoteSource &&
      other.id == id &&
      other.origin == origin &&
      other.chapter == chapter;

  @override
  int get hashCode => Object.hash(id, origin, chapter);
}

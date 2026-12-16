/// Wire-compatible with StudyMarker and StudyDraft. Tags identify a layout,
/// never the origin or trustworthiness of a passage.
enum EntryFormat { note, reflection, flashcard }

class StudyEntry {
  const StudyEntry(this.format, this.front, {this.back = '', this.suffix = ''});
  final EntryFormat format;
  final String front, back, suffix;
  bool get complete =>
      format == EntryFormat.note ||
      front.trim().isNotEmpty && back.trim().isNotEmpty;

  factory StudyEntry.parse(String raw) {
    final plain = StudyEntry(EntryFormat.note, raw);
    final marker = RegExp(
      r'\n\n#(explanation|recap|reflection|flashcard)$',
    ).firstMatch(raw);
    if (marker == null) return plain;
    final body = raw.substring(0, marker.start);
    final format = EntryFormat.values
        .where((v) => v.name == marker[1])
        .firstOrNull;
    if (format == null) {
      return body.trim().isEmpty
          ? plain
          : StudyEntry(EntryFormat.note, body, suffix: marker[0]!);
    }
    final divider = body.contains('\n\n---\n\n') ? '\n\n---\n\n' : '\n\n';
    final at = body.indexOf(divider);
    if (at < 0) return plain;
    final parts = StudyEntry(
      format,
      body.substring(0, at),
      back: body.substring(at + divider.length),
    );
    return parts.complete ? parts : plain;
  }

  StudyEntry convert(EntryFormat next) {
    if (next == format) return this;
    if (next == EntryFormat.note) {
      return StudyEntry(
        next,
        [front, back].where((s) => s.trim().isNotEmpty).join('\n\n'),
        suffix: suffix,
      );
    }
    if (format == EntryFormat.note) {
      final split = front.indexOf('\n\n');
      return StudyEntry(
        next,
        split < 0 ? front : front.substring(0, split),
        back: split < 0 ? '' : front.substring(split + 2),
        suffix: suffix,
      );
    }
    return StudyEntry(next, front, back: back, suffix: suffix);
  }

  bool changedFrom(String source) =>
      body.trim() != source.trim() &&
      [front, back, source].any((s) => s.trim().isNotEmpty);

  String get body {
    if (format == EntryFormat.note) {
      return front.trim().isEmpty || front.endsWith(suffix)
          ? front
          : front + suffix;
    }
    final divider = front.trim().contains('\n\n') ? '\n\n---\n\n' : '\n\n';
    return '${front.trim()}$divider${back.trim()}\n\n#${format.name}';
  }
}

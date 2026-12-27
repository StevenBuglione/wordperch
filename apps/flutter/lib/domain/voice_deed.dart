enum DeedState {
  asks,
  unclear,
  saving,
  done,
  saved,
  already,
  undone,
  dismissed,
  edge,
  failed,
  unknown,
}

class VoiceDeed {
  const VoiceDeed(
    this.state, {
    this.id = '',
    this.action = '',
    this.reason = '',
    this.words,
    this.quote,
    this.undo = false,
    this.ahead = false,
    this.chapter,
  });

  const VoiceDeed.unclear(String reason)
    : this(DeedState.unclear, reason: reason);

  VoiceDeed.outcome({
    required this.id,
    required this.action,
    required String state,
    String? reason,
    bool? undo,
    this.chapter,
  }) : state = switch (state) {
         'done' => DeedState.done,
         'saved' => DeedState.saved,
         'already' => DeedState.already,
         'undone' => DeedState.undone,
         'dismissed' => DeedState.dismissed,
         'edge' => DeedState.edge,
         _ => DeedState.failed,
       },
       reason = reason ?? '',
       undo = undo ?? false,
       ahead = false,
       words = null,
       quote = null;

  static const onlyNamed = 'only_named';

  bool get lacksNumbers => state == DeedState.unclear && reason == onlyNamed;

  final DeedState state;
  final String id, action, reason;
  final String? words, quote;
  final bool undo, ahead;
  final int? chapter;

  static const marks = {'note', 'bookmark'};

  bool get asks => state == DeedState.asks;
  bool get moved => state == DeedState.done && !marks.contains(action) && undo;
  bool get undoable => state == DeedState.saved && undo;
  bool get changedMarks =>
      state == DeedState.saved || state == DeedState.undone;
  bool get awaitsReceipt =>
      state == DeedState.saving && marks.contains(action) && id.isNotEmpty;

  VoiceDeed as(DeedState next, {String reason = '', bool undo = false}) =>
      VoiceDeed(
        next,
        id: id,
        action: action,
        reason: reason,
        words: words,
        quote: quote,
        undo: undo,
        ahead: ahead,
        chapter: chapter,
      );

  VoiceDeed? afterMoreWords() =>
      asks || undoable || awaitsReceipt || state == DeedState.unknown
      ? this
      : null;

  VoiceDeed? afterLosingTheTalk() => switch (state) {
    DeedState.asks => as(DeedState.dismissed),
    _ => this,
  };
}

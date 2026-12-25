import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/voice_wire.dart' show VoicePurpose;
import '../../domain/returning.dart';
import '../../kit.dart';
import '../../ui/catch_up/look.dart';
import '../../ui/wp_glyph.dart';
import '../front/cover_faces.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../live/talk.dart' show TalkReason;
import '../reading_spot.dart';
import 'talk.dart';
import 'voices.dart';
import 'words.dart';

class ReturnCard extends StatefulWidget {
  const ReturnCard(
    this.session,
    this.book,
    this.returning, {
    required this.read,
    this.talk,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final HomeReturn returning;
  final VoidCallback read;
  final ValueChanged<TalkReason>? talk;

  @override
  State<ReturnCard> createState() => _ReturnCardState();
}

class _ReturnCardState extends State<ReturnCard> {
  Set<VoicePurpose> _purposes = const {};

  @override
  void initState() {
    super.initState();
    unawaited(_voices());
  }

  @override
  void didUpdateWidget(ReturnCard old) {
    super.didUpdateWidget(old);
    final same = old.book.id == widget.book.id;
    if (same && (old.talk != null || widget.talk == null)) return;
    if (!same) _purposes = const {};
    unawaited(_voices());
  }

  Future<void> _voices() async {
    if (widget.talk == null) return;
    final book = widget.book.id;
    final found = await purposesFor(widget.session, book);
    if (mounted && book == widget.book.id) setState(() => _purposes = found);
  }

  void _start(VoicePurpose purpose) {
    final (:href, :offset, chapter: _) = widget.returning.stopped;
    widget.talk!((purpose: purpose, place: (href: href, offset: offset)));
  }

  VoidCallback? _held(BuildContext card) =>
      widget.talk != null && _purposes.contains(VoicePurpose.remember)
      ? () => unawaited(
          chooseReturnTalk(
            card,
            _start,
            origin: AlignmentDirectional.bottomStart,
          ),
        )
      : null;

  (String, String?) _said(BuildContext context) =>
      returnSaid(context, widget.returning);

  bool _readOn(ReadingSpot? spot) =>
      hasReadOn(widget.returning, widget.book, spot);

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: widget.session.readingSpot,
    builder: (context, spot, _) =>
        _readOn(spot) ? const SizedBox.shrink() : _card(context),
  );

  Widget _card(BuildContext context) {
    final talks =
        widget.talk != null && _purposes.contains(VoicePurpose.catchUp);
    final (now, ago) = _said(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 30, UiEdge.page, 0),
      child: ValueListenableBuilder(
        valueListenable: CoverFaces.of(
          widget.session,
        ).watch(CoverRef.of(widget.book)),
        builder: (card, face, _) => AnimatedContainer(
          duration: motion(context, 280),
          decoration: BoxDecoration(
            color: LeafLook.cardOf(face?.hue, Tones.of(context)),
            borderRadius: BorderRadius.circular(UiCorner.group),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Press(
                [now, ?ago].join('. '),
                widget.read,
                Padding(
                  padding: EdgeInsets.fromLTRB(20, 18, 20, talks ? 4 : 18),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      text(now, 20, weight: FontWeight.w600),
                      if (ago != null)
                        text(ago, 16, color: Tones.of(context).coverCaption),
                    ],
                  ),
                ),
                onLongPress: _held(card),
                radius: UiCorner.group,
                grow: false,
              ),
              if (talks) _talk(card),
            ],
          ),
        ),
      ),
    );
  }

  Widget _talk(BuildContext card) => Press(
    card.words.catchUpTalk,
    () => _start(VoicePurpose.catchUp),
    Padding(
      padding: const EdgeInsets.fromLTRB(20, 10, 20, 18),
      child: Row(
        spacing: 9,
        children: [
          WpGlyph(Icons.graphic_eq, size: 22, color: Tones.of(card).ink),
          Flexible(
            child: text(
              card.words.catchUpTalk,
              17,
              weight: FontWeight.w600,
              tracking: -.3,
            ),
          ),
        ],
      ),
    ),
    onLongPress: _held(card),
    radius: UiCorner.group,
    grow: false,
  );
}

(String, String?) returnSaid(BuildContext context, HomeReturn returning) {
  final words = ReturnWords(context.words);
  final ago = words.ago(returning.awayAt(DateTime.now()));
  if (returning.sentence case final sentence? when sentence.isNotEmpty) {
    return (sentence, null);
  }
  return switch (returning.stopped.chapter) {
    final chapter? => (context.words.catchUpStopped(chapter), ago),
    null => (ago, null),
  };
}

bool hasReadOn(HomeReturn returning, CatalogBook book, ReadingSpot? spot) {
  final (:href, :offset, chapter: _) = returning.stopped;
  final left = spot?.book.id == book.id ? spot?.left : null;
  return left != null && left != (href: href, offset: offset);
}

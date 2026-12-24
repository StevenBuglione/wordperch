import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/notebook.dart';
import '../data/offline/storage.dart';
import '../domain/study_entry.dart';
import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';

class CardRound extends StatefulWidget {
  const CardRound(this.notebook, this.cards, {super.key});
  final Notebook notebook;
  final List<Json> cards;
  @override
  State<CardRound> createState() => _CardRound();
}

class _CardRound extends State<CardRound> {
  int at = 0;
  bool revealed = false, saving = false;
  ({bool recalled, String id})? pending;
  StreamSubscription<void>? updates;
  late final int conflicts;
  @override
  void initState() {
    super.initState();
    conflicts = widget.notebook.reviews?.conflicts ?? 0;
    updates = widget.notebook.reviews?.events.listen((_) => changed());
    _skip();
  }

  void _skip() {
    final queue = widget.notebook.reviews;
    if (queue == null) return;
    while (at < widget.cards.length &&
        !queue.available(widget.cards[at]['review'] as Json)) {
      at++;
      revealed = false;
      pending = null;
    }
  }

  void changed() => setState(_skip);
  @override
  void dispose() {
    unawaited(updates?.cancel());
    super.dispose();
  }

  Future<void> grade(bool recalled) async {
    if (saving || at >= widget.cards.length) return;
    final queue = widget.notebook.reviews;
    if (queue != null) {
      setState(() => saving = true);
      try {
        final review = widget.cards[at]['review'] as Json;
        final saved = await queue.record(review, recalled);
        if (mounted && !saved && queue.available(review)) {
          throw const StorageFailure();
        }
      } on StorageFailure {
        if (mounted) {
          toast(context, context.words.studyReviewUnsaved);
        }
      } finally {
        if (mounted) setState(() => saving = false);
      }
      return;
    }
    final request = pending ??= (recalled: recalled, id: const Uuid().v4());
    setState(() => saving = true);
    try {
      await widget.notebook.grade(
        widget.cards[at]['review'] as Json,
        request.recalled,
        operation: request.id,
      );
      if (mounted) {
        setState(() {
          at++;
          revealed = false;
          pending = null;
        });
      }
    } on Object catch (e) {
      if (mounted) {
        if (e is ApiFailure && (e.status == 404 || e.status == 409)) {
          toast(context, context.words.clientThisCardChangedOnAnotherDevice);
          Navigator.pop(context);
          return;
        }
        toast(context, humanError(e));
      }
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final queue = widget.notebook.reviews;
    if (at >= widget.cards.length) {
      final summary = queue?.pending == true
          ? 'Saved on this device. Waiting to sync.'
          : queue != null && queue.conflicts != conflicts
          ? 'A card changed elsewhere. The latest version is in Notes.'
          : at == 0
          ? 'No flashcards are due right now.'
          : at == 1
          ? 'One card reviewed. Your next review is scheduled.'
          : '$at cards reviewed. Your next reviews are scheduled.';
      return Subpage.flowing(
        context.words.notesReview,
        (context) => Center(
          child: ListView(
            shrinkWrap: true,
            padding: flowInsets(context, const EdgeInsets.all(24)),
            children: [
              text(
                context.words.studyAllCaughtUp,
                tv ? 54 : 32,
                label: true,
                align: TextAlign.center,
                phone: PhoneText.title,
              ),
              gap(12),
              Semantics(
                liveRegion: true,
                child: text(
                  summary,
                  tv ? 26 : 18,
                  align: TextAlign.center,
                  lines: 5,
                  phone: PhoneText.body,
                ),
              ),
              gap(26),
              Center(
                child: action(
                  context.words.commonDone,
                  Icons.check,
                  () => Navigator.pop(context),
                  primary: true,
                  first: true,
                  tv: tv,
                ),
              ),
            ],
          ),
        ),
      );
    }
    final card = widget.cards[at],
        entry = StudyEntry.parse(card['body'] as String);
    final days = switch ((card['review'] as Json)['streak']) {
      0 => 1,
      1 => 3,
      2 => 7,
      3 => 14,
      _ => 30,
    };
    return Subpage.flowing(
      context.words.notesReview,
      (context) => Center(
        child: SingleChildScrollView(
          padding: flowInsets(context, const EdgeInsets.all(24)),
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: tv ? 1000 : 700),
            child: Column(
              key: ValueKey((at, revealed)),
              mainAxisSize: MainAxisSize.min,
              children: [
                text(
                  '${card["bookTitle"]}   ·   ${at + 1} of ${widget.cards.length}',
                  tv ? 25 : 16,
                  color: gold,
                  lines: 2,
                  phone: PhoneText.body,
                ),
                gap(26),
                text(
                  entry.front,
                  tv ? 56 : 32,
                  label: true,
                  height: 1.28,
                  align: TextAlign.center,
                  lines: 100,
                  phone: PhoneText.title,
                ),
                if (revealed) ...[
                  gap(24),
                  const Divider(),
                  gap(24),
                  text(
                    entry.back,
                    tv ? 38 : 22,
                    height: 1.5,
                    align: TextAlign.center,
                    lines: 200,
                    phone: PhoneText.lead,
                  ),
                ],
                gap(35),
                if (saving)
                  const CircularProgressIndicator.adaptive()
                else if (!revealed)
                  action(
                    context.words.clientShowAnswer,
                    Icons.visibility_outlined,
                    () => setState(() => revealed = true),
                    primary: true,
                    first: true,
                    tv: tv,
                  )
                else if (pending != null)
                  action(
                    context.words.clientRetryThisGrade,
                    Icons.refresh,
                    () => grade(pending!.recalled),
                    tv: tv,
                    first: true,
                  )
                else
                  Wrap(
                    alignment: WrapAlignment.center,
                    spacing: 14,
                    runSpacing: 10,
                    children: [
                      action(
                        context.words.studyAgain_10Min,
                        Icons.replay,
                        () => grade(false),
                        tv: tv,
                      ),
                      action(
                        'Got it  ·  $days ${days == 1 ? 'day' : 'days'}',
                        Icons.check,
                        () => grade(true),
                        primary: true,
                        first: true,
                        tv: tv,
                      ),
                    ],
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

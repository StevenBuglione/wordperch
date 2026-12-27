import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/notebook.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'review_round.dart';

class CardRound extends StatefulWidget {
  const CardRound(this.notebook, this.cards, {super.key});
  final Notebook notebook;
  final List<Json> cards;
  @override
  State<CardRound> createState() => _CardRound();
}

class _CardRound extends State<CardRound> {
  late final round = ReviewRound(widget.notebook, widget.cards)
    ..addListener(_changed);

  void _changed() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    round
      ..removeListener(_changed)
      ..dispose();
    super.dispose();
  }

  Future<void> grade(bool recalled) async {
    final trouble = await round.grade(recalled);
    if (trouble == null || !mounted) return;
    final words = context.words;
    toast(context, switch (trouble) {
      GradeTrouble.unsaved => words.studyReviewUnsaved,
      GradeTrouble.changed => words.clientThisCardChangedOnAnotherDevice,
      GradeTrouble.refused => humanError(round.error!),
    });
    if (trouble == GradeTrouble.changed) leavePage(context);
  }

  @override
  Widget build(BuildContext context) {
    final at = round.at;
    final queue = widget.notebook.reviews;
    if (round.over) {
      final summary = queue?.pending == true
          ? 'Saved on this device. Waiting to sync.'
          : queue != null && queue.conflicts != round.conflicts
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
                32,
                label: true,
                align: TextAlign.center,
                phone: PhoneText.title,
              ),
              gap(12),
              Semantics(
                liveRegion: true,
                child: text(
                  summary,
                  18,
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
                ),
              ),
            ],
          ),
        ),
      );
    }
    final card = round.card, entry = round.entry, days = round.days;
    return Subpage.flowing(
      context.words.notesReview,
      (context) => Center(
        child: SingleChildScrollView(
          padding: flowInsets(context, const EdgeInsets.all(24)),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 700),
            child: Column(
              key: ValueKey((at, round.revealed)),
              mainAxisSize: MainAxisSize.min,
              children: [
                text(
                  '${card["bookTitle"]}   ·   ${at + 1} of ${widget.cards.length}',
                  16,
                  color: gold,
                  lines: 2,
                  phone: PhoneText.body,
                ),
                gap(26),
                text(
                  entry.front,
                  32,
                  label: true,
                  height: 1.28,
                  align: TextAlign.center,
                  lines: 100,
                  phone: PhoneText.title,
                  heading: true,
                ),
                if (round.revealed) ...[
                  gap(24),
                  const Divider(),
                  gap(24),
                  text(
                    entry.back,
                    22,
                    height: 1.5,
                    align: TextAlign.center,
                    lines: 200,
                    phone: PhoneText.lead,
                  ),
                ],
                gap(35),
                if (round.saving)
                  const CircularProgressIndicator.adaptive()
                else if (!round.revealed)
                  action(
                    context.words.clientShowAnswer,
                    Icons.visibility_outlined,
                    round.reveal,
                    primary: true,
                    first: true,
                  )
                else if (round.pending case final pending?)
                  action(
                    context.words.clientRetryThisGrade,
                    Icons.refresh,
                    () => grade(pending.recalled),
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
                      ),
                      action(
                        'Got it  ·  $days ${days == 1 ? 'day' : 'days'}',
                        Icons.check,
                        () => grade(true),
                        primary: true,
                        first: true,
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

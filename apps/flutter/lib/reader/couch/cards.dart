import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/notebook.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../../ui/couch/glass.dart';
import '../../ui/leave_page.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../review_round.dart';
import 'panes.dart';
import 'rows.dart';

class CouchCards extends StatefulWidget {
  const CouchCards(this.notebook, this.cards, {super.key});
  final Notebook notebook;
  final List<Json> cards;

  @override
  State<CouchCards> createState() => _CouchCardsState();
}

class _CouchCardsState extends State<CouchCards> {
  late final round = ReviewRound(widget.notebook, [...widget.cards])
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

  Future<void> _grade(bool recalled) async {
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
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: Tones.of(context).canvas,
    body: FlatGlass(
      true,
      child: SafeArea(
        child: Center(
          child: SizedBox(
            width: 1240,
            child: round.over ? _over(context) : _card(context),
          ),
        ),
      ),
    ),
  );

  Widget _over(BuildContext context) {
    final words = context.words;
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        text(
          words.studyAllCaughtUp,
          CouchText.page,
          bold: true,
          tracking: -1.2,
          align: TextAlign.center,
        ),
        if (round.at > 0) ...[
          gap(18),
          Semantics(
            liveRegion: true,
            child: text(
              round.at == 1
                  ? words.couchCardsOne
                  : words.couchCardsMany(round.at),
              CouchText.name,
              color: muted,
              align: TextAlign.center,
            ),
          ),
        ],
        gap(44),
        CouchButton(
          words.commonDone,
          Icons.check,
          () => Navigator.pop(context),
          first: true,
        ),
      ],
    );
  }

  Widget _card(BuildContext context) {
    final words = context.words;
    final entry = round.entry;
    final book = round.card['bookTitle'] as String? ?? '';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        text(
          [
            if (book.isNotEmpty) book,
            words.notesReviewProgress(round.at + 1, round.cards.length),
          ].join('  ·  '),
          CouchText.body,
          color: muted,
          align: TextAlign.center,
          lines: 1,
        ),
        Expanded(
          child: Center(
            child: SingleChildScrollView(
              key: ValueKey((round.at, round.revealed)),
              child: Column(
                children: [
                  _words(entry.front, CouchText.page, 1.24, bold: true),
                  if (round.revealed) ...[
                    gap(40),
                    _words(entry.back, 36, 1.46),
                  ],
                ],
              ),
            ),
          ),
        ),
        gap(30),
        ConstrainedBox(
          constraints: BoxConstraints(minHeight: CouchButton.heightIn(context)),
          child: round.saving
              ? const Center(
                  heightFactor: 1,
                  child: CircularProgressIndicator(),
                )
              : Wrap(
                  key: ValueKey(('answers', round.at, round.revealed)),
                  alignment: WrapAlignment.center,
                  spacing: 24,
                  runSpacing: 20,
                  children: _answers(words),
                ),
        ),
      ],
    );
  }

  Widget _words(String said, double size, double height, {bool bold = false}) {
    final words = text(
      said,
      size,
      bold: bold,
      tracking: bold ? -1 : 0,
      height: height,
      align: TextAlign.center,
    );
    return said.length > 360
        ? ReadStep(words)
        : Padding(
            padding: const EdgeInsets.symmetric(horizontal: ReadStep.inset),
            child: words,
          );
  }

  List<Widget> _answers(ReaderStrings words) => [
    if (!round.revealed)
      CouchButton(
        words.clientShowAnswer,
        Icons.visibility_outlined,
        round.reveal,
        first: true,
      )
    else if (round.pending case final pending?)
      CouchButton(
        words.clientRetryThisGrade,
        Icons.refresh,
        () => unawaited(_grade(pending.recalled)),
        first: true,
      )
    else ...[
      CouchButton(
        words.studyAgain_10Min,
        Icons.replay,
        () => unawaited(_grade(false)),
      ),
      CouchButton(
        round.days == 1 ? words.couchKnewDay : words.couchKnewDays(round.days),
        Icons.check,
        () => unawaited(_grade(true)),
        first: true,
      ),
    ],
  ];
}

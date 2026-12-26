import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/quiet_question.dart';
import '../../ui/named_line.dart';
import '../../ui/press.dart';
import '../../ui/quiet_question.dart';
import '../../ui/tokens.dart';
import '../../ui/typography.dart';
import '../chapter_name.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../page_taps.dart';
import 'desk.dart';

typedef QuietGo = Future<void> Function(String href, int offset);

class QuietTalk extends StatelessWidget {
  const QuietTalk(
    this.desk,
    this.line,
    this.under, {
    required this.ink,
    required this.go,
    super.key,
  });
  final QuietDesk desk;
  final QuietLine line;
  final int? under;
  final Color ink;
  final QuietGo go;

  Future<void> _try(BuildContext context, Future<bool> work) async {
    if (await work || !context.mounted) return;
    toast(context, context.words.quietNotKept);
  }

  @override
  Widget build(BuildContext context) => switch (line) {
    _ when desk.stopped => _stopped(context),
    final QuietAsk ask => _ask(context, ask),
    final QuietBack back => _back(context, back),
  };

  Widget _ask(BuildContext context, QuietAsk ask) {
    final words = context.words;
    final (:number, :name) = chapterCalled(desk.r, ask.chapter);
    return QuietQuestion(
      ask.words,
      ask.choices,
      about: under == ask.chapter
          ? null
          : (
              name: name ?? '',
              said: number != null
                  ? (_) => words.quietAbout(number)
                  : words.quietAboutNamed,
            ),
      chosen: desk.chosen,
      ink: ink,
      choose: (choice) => unawaited(_try(context, desk.choose(choice))),
      stopping: words.quietStop,
      stop: () => unawaited(_try(context, desk.stop(on: true))),
      after: words.quietComesBack,
      own: OwnTap.new,
    );
  }

  Widget _stopped(BuildContext context) {
    final words = context.words;
    return Wrap(
      alignment: WrapAlignment.spaceBetween,
      crossAxisAlignment: WrapCrossAlignment.center,
      spacing: 16,
      children: [
        Semantics(
          liveRegion: true,
          child: QuietWords(words.quietStopped, ink, faint: true),
        ),
        OwnTap(
          Press(
            words.voiceUndo,
            () => unawaited(_try(context, desk.stop(on: false))),
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: UiSize.iconButton),
              child: Align(
                widthFactor: 1,
                heightFactor: 1,
                child: QuietWords(words.voiceUndo, ink),
              ),
            ),
            radius: 10,
          ),
        ),
      ],
    );
  }

  Widget _back(BuildContext context, QuietBack back) {
    final words = context.words, line = back.line;
    final (:number, :name) = chapterCalled(desk.r, back.chapter);
    String said(String name) => number != null
        ? words.quietThought(number, back.thought)
        : words.quietThoughtNamed(name, back.thought);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        NamedLine(
          name ?? '',
          16,
          line: (name) => '${said(name)} ${back.words}',
          lines: 5,
          color: ink.withValues(alpha: .84),
          phone: PhoneText.body,
          height: 1.35,
        ),
        const SizedBox(height: 8),
        OwnTap(
          Press(
            line.words,
            () => unawaited(go(line.href, line.start)),
            text(line.words, 19, book: true, color: ink, height: 1.4),
            radius: 10,
          ),
        ),
      ],
    );
  }
}

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/catalog.dart';
import '../../domain/chat_answer.dart';
import '../../kit.dart';
import '../../ui/orb_light.dart' show OrbColors;
import '../answers/card.dart';
import '../artwork.dart';
import '../chat/answer_text.dart';
import '../chat/message.dart';
import '../couch/picture.dart';
import '../couch/rows.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../live/orb.dart';
import 'pause.dart';

class GuestAnswer extends StatelessWidget {
  const GuestAnswer(
    this.session, {
    required this.book,
    required this.turn,
    required this.hears,
    required this.writing,
    required this.missed,
    required this.task,
    required this.scroll,
    required this.pause,
    required this.goOn,
    required this.reads,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final ({Json? question, Json? answer}) turn;
  final bool hears, writing, missed, reads;
  final Json? task;
  final ScrollController scroll;
  final GuestPause pause;
  final VoidCallback goOn;

  static const _words = 41.0, _wide = 1210.0, _cover = Size(320, 480);
  static const OrbColors _orb = (
    first: Color(0xffe9b25a),
    second: Color(0xffd98a3d),
  );

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.4,
    child: Stack(
      children: [
        Positioned(
          left: 96,
          top: 84,
          bottom: 186,
          width: book == null ? _wide + 300 : _wide,
          child: _told(context),
        ),
        if (book case final book?)
          Positioned(
            right: 96,
            top: 96,
            width: _cover.width,
            child: BookCover(
              session,
              book,
              _cover.height,
              lifted: true,
              alignment: Alignment.topRight,
            ),
          ),
        Positioned(left: 96, right: 96, bottom: 72, child: _foot(context)),
      ],
    ),
  );

  Widget _foot(BuildContext context) {
    final w = context.words;
    return Row(
      spacing: 32,
      children: [
        action(
          reads ? w.tvGuestGoOn : w.tvGuestClose,
          null,
          goOn,
          tv: true,
          first: true,
        ),
        ValueListenableBuilder(
          valueListenable: pause.left,
          builder: (context, left, _) => left == null
              ? const SizedBox.shrink()
              : text(w.tvGuestGoesOn(left), CouchText.small, color: muted),
        ),
      ],
    );
  }

  Widget _told(BuildContext context) {
    final w = context.words, question = turn.question, answer = turn.answer;
    if (question == null && answer == null) {
      return missed
          ? _still(w.tvGuestMissed, null)
          : hears
          ? _still(w.tvGuestListening, w.tvGuestSay, orb: true)
          : const Center(
              child: SizedBox.square(
                dimension: 48,
                child: CircularProgressIndicator(strokeWidth: 3),
              ),
            );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (hears) ...[
          Row(
            spacing: 16,
            children: [
              const OrbDot(_orb, size: 30),
              text(w.tvGuestListening, CouchText.small, color: muted, lines: 1),
            ],
          ),
          gap(22),
        ],
        if (question != null)
          Semantics(
            header: true,
            child: text(
              bodyText(question),
              CouchText.name,
              color: muted,
              height: 1.34,
              lines: 3,
            ),
          ),
        gap(28),
        Expanded(child: _answer(context, answer)),
      ],
    );
  }

  Widget _answer(BuildContext context, Json? answer) {
    final w = context.words;
    if (answer == null) {
      return Align(
        alignment: AlignmentDirectional.topStart,
        child: missed
            ? text(w.tvGuestMissed, CouchText.head, height: 1.4)
            : StepsLine(
                (task == null
                        ? null
                        : stepsLine(
                            task!,
                            DateTime.now().millisecondsSinceEpoch,
                          )) ??
                    w.couchThinking,
              ),
      );
    }
    final body = bodyText(answer), problem = problemText(answer, task);
    return ShaderMask(
      blendMode: BlendMode.dstIn,
      shaderCallback: (box) => const LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [Color(0xff000000), Color(0x00000000)],
        stops: [.9, 1],
      ).createShader(box),
      child: SingleChildScrollView(
        controller: scroll,
        padding: const EdgeInsets.only(bottom: 90),
        child: Semantics(
          liveRegion: !writing,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 32,
            children: [
              if (body.isNotEmpty) AnswerText(body, _words, arriving: writing),
              if (problem != null)
                text(problem, CouchText.name, color: muted, height: 1.4),
              for (final picture in keptPictures(answer))
                CouchPicture(
                  width: 720,
                  child: PictureCard(picture, null, ask: (_) {}),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _still(String title, String? line, {bool orb = false}) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (orb) ...[const OrbDot(_orb, size: 128), gap(44)],
      Semantics(
        liveRegion: true,
        child: text(title, 64, bold: true, tracking: -1.2, lines: 3),
      ),
      if (line != null) ...[
        gap(18),
        text(line, CouchText.name, color: muted, height: 1.4, lines: 3),
      ],
    ],
  );
}

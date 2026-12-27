import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/voice_wire.dart' show VoicePurpose;
import '../../domain/catch_up.dart';
import '../../ui/catch_up/leaf.dart';
import '../../ui/catch_up/look.dart';
import '../../ui/catch_up/turned.dart';
import '../../ui/tones.dart';
import '../chapter_name.dart';
import '../corners/room.dart';
import '../display_options.dart';
import '../i18n/language.dart';
import '../page_tone.dart';
import '../test_me/open.dart';
import 'desk.dart';
import 'talk.dart';
import 'visit.dart';
import 'words.dart';

class ReturnOver extends StatelessWidget {
  const ReturnOver(this.desk, {required this.go, this.talk, super.key});
  final ReturnDesk desk;
  final Future<void> Function(int section, int offset) go;
  final ReturnTalk? Function()? talk;

  static const _widest = 560.0;

  ReturnVisit get visit => desk.visit;

  void _open(BookLine line) {
    final r = visit.r;
    final section = r.edition.chapters.indexOf(line.href);
    if (section < 0) return;
    desk.turned.currentState?.turn();
    unawaited(go(section, line.start));
  }

  Future<void> _test(BuildContext context) async {
    final left = await openTestMe(
      context,
      desk.session,
      desk.book,
      desk.test!,
      reads: true,
    );
    if (left == null) return;
    left.line == null ? desk.turned.currentState?.turn() : _open(left.line!);
  }

  void _start(ValueChanged<VoicePurpose> talk, VoicePurpose kind) {
    talk(kind);
    Timer(const Duration(milliseconds: 900), visit.close);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: desk,
    builder: (context, _) {
      final found = visit.found;
      if (!visit.leaf || found == null) return const SizedBox.shrink();
      final room = CornerRoom.of(context);
      final words = ReturnWords(context.words);
      final talks = talk?.call();
      final paper = PageTone.of(context, visit.r).palette(context).background;
      final tones = pageControlsTone(context, paper);
      return Positioned(
        left: 10,
        right: 10,
        top: room.close.bottom + 10,
        bottom: room.bottom + 2,
        child: Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _widest),
            child: ToneScope(
              tones,
              child: LeafLook(
                hue: desk.hue,
                tones: tones,
                child: TurnedLeaf(
                  key: desk.turned,
                  arrives: visit.arrives,
                  gone: visit.close,
                  child: CatchUpLeaf(
                    found.story,
                    heading: words.heading(switch (found.story.chapter) {
                      final chapter? => words.chapter(chapter),
                      null => chapterShort(context.words, visit.r),
                    }, visit.away),
                    words: words,
                    go: _open,
                    people: desk.people,
                    ask: desk.ask,
                    asking: visit.asking,
                    failed: visit.failed,
                    talk: talks == null
                        ? null
                        : () => _start(talks.start, VoicePurpose.catchUp),
                    test: desk.test == null
                        ? null
                        : () => unawaited(_test(context)),
                    held: talks == null || !talks.remembers
                        ? null
                        : (anchor) => unawaited(
                            chooseReturnTalk(
                              anchor,
                              (kind) => _start(talks.start, kind),
                            ),
                          ),
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    },
  );
}

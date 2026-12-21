import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../presets.dart';
import '../library/covers.dart';
import '../reader/reader.dart';
import 'composer.dart';
import 'conversations.dart';
import 'models.dart';

class ReadingReply extends StatefulWidget {
  const ReadingReply(this.d, this.visit, {super.key});
  final Display d;
  final Visit visit;
  @override
  State<ReadingReply> createState() => _ReadingReply();
}

class _ReadingReply extends State<ReadingReply> {
  final draft = TextEditingController();
  late final nav = context.read<AppNavigation>();
  late final session = nav.data;
  late final page = Visit(Destination.page, widget.visit.id);
  late final source = session.book == 0 && session.chapter == 6
      ? passage
      : session.text;
  late final answer = source == passage
      ? 'She’s working out how long Jory has before the gate closes.\n\nEach tide line marks one hour. Her mother taught her to read the map like a clock.'
      : session.current.summary;
  void expand([String? question]) {
    final chats = context.read<Conversations>();
    chats.record(session.book, 'Explain this passage', answer);
    if (question != null && question.trim().isNotEmpty) {
      chats.advance(
        Example.clips,
        ReadingScope.from(session.book),
        session.model,
        prompt: question,
      );
    }
    session.scope = chats.latest!.scope;
    session.prompt = chats.latest!.prompt;
    session.answer = chats.latest!.answer;
    nav.open(Scene.answer);
  }

  @override
  void dispose() {
    draft.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    return Stack(
      fit: StackFit.expand,
      children: [
        ExcludeFocus(child: IgnorePointer(child: Reader(d, page))),
        ModalBarrier(
          onDismiss: nav.back,
          color: Colors.black38,
          semanticsLabel: 'Return to page',
        ),
        Align(
          alignment: d.split ? Alignment.centerRight : Alignment.bottomCenter,
          child: GestureDetector(
            onVerticalDragEnd: (details) {
              if ((details.primaryVelocity ?? 0) > 300) nav.back();
            },
            child: Container(
              constraints: BoxConstraints(
                maxWidth: d.couch ? 880 : 570,
                maxHeight: d.split ? double.infinity : d.h * .68,
              ),
              padding: EdgeInsets.fromLTRB(
                18,
                d.split ? d.top + 12 : 10,
                18,
                d.bottom + 8,
              ),
              decoration: BoxDecoration(
                color: const Color(0xf51b1b1e),
                borderRadius: BorderRadius.vertical(
                  top: Radius.circular(d.split ? 0 : 28),
                ),
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (!d.short)
                    Row(
                      children: [
                        Expanded(
                          child: text('Explanation', d.sectionSize, bold: true),
                        ),
                        circle(
                          'Expand',
                          Icons.open_in_full,
                          expand,
                          flat: true,
                        ),
                        circle('Close', Icons.close, nav.back, flat: true),
                      ],
                    ),
                  Flexible(
                    child: SingleChildScrollView(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          gap(14),
                          text(answer, d.couch ? 33 : 19, height: 1.4),
                          gap(12),
                          if (source == passage)
                            ToolRow(
                              d,
                              'Chapter 2 · Her mother’s lesson',
                              () => nav.go(Destination.scenePassage, id: 0),
                              icon: Icons.menu_book,
                            ),
                          Wrap(
                            children: [
                              action(
                                'Save to Notebook',
                                Icons.bookmark_outline,
                                () {
                                  if (d.couch) {
                                    nav.go(Destination.sceneNote);
                                    return;
                                  }
                                  session.notes.insert(
                                    0,
                                    Note(
                                      'Chapter ${session.chapter + 1}',
                                      answer,
                                      session.book,
                                      session.chapter + 1,
                                      source,
                                    ),
                                  );
                                  session.selected = session.notes.first;
                                  nav.open(Scene.notes);
                                },
                                flat: true,
                                tv: d.couch,
                              ),
                              action(
                                'Brainstorm',
                                Icons.hub_outlined,
                                () => nav.go(
                                  source == passage
                                      ? Destination.ideas
                                      : Destination.anchorIdea,
                                ),
                                flat: true,
                                tv: d.couch,
                              ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),
                  gap(8),
                  if (d.couch)
                    action(
                      'Expand',
                      Icons.open_in_full,
                      expand,
                      tv: true,
                      primary: true,
                      first: true,
                    )
                  else
                    Composer(
                      d,
                      draft,
                      () => nav.go(Destination.compose),
                      () async {
                        await sheet(context, 'Model', AssistantPicker(d));
                        if (mounted) setState(() {});
                      },
                      () => nav.go(Destination.sceneVoice),
                      expand,
                      true,
                    ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}

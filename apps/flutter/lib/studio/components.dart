import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../reader/device_style.dart';
import '../reader/page_modes.dart';
import '../ui/adaptive.dart';
import '../ui/phone_tabs.dart';

class Components extends StatefulWidget {
  const Components(this.style, {super.key});
  final DeviceStyle style;

  @override
  State<Components> createState() => _Components();
}

class _Components extends State<Components> {
  bool playing = false;
  int selection = 0;
  bool choosing = false;
  int mode = 2;
  Widget _tabs(BuildContext context, bool tv) {
    void pick(int i) => setState(() => selection = i);
    const marks = [
      ('Home', Icons.home_outlined),
      ('Library', Icons.auto_stories_outlined),
      ('Chats', Icons.chat_bubble_outline_rounded),
      ('Notebook', Icons.edit_note_rounded),
      ('Search', Icons.search),
    ];
    if (displayOf(context).mobile) {
      final buttons = [
        for (final (i, mark) in marks.indexed)
          (
            title: mark.$1,
            icon: mark.$2,
            open: () => pick(i),
            selected: selection == i,
          ),
      ];
      return PhoneTabs(
        tabs: buttons.sublist(0, 4),
        search: buttons.last,
        chosen: selection < 4 ? selection : -1,
        labels: true,
      );
    }
    return GlassTabs(
      index: selection,
      phone: false,
      tv: tv,
      labels: true,
      tabs: [
        for (final (i, mark) in marks.indexed)
          (title: mark.$1, icon: mark.$2, open: () => pick(i), focus: null),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final tones = interfaceTones(context, widget.style);
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: readerTheme(tones),
      home: StyleScope(
        widget.style,
        child: AccessibleInterface(
          ToneScope(
            tones,
            child: Scaffold(
              body: SafeArea(
                child: Builder(
                  builder: (context) {
                    final tv = televisionOf(context);
                    void toggle() => setState(() => playing = !playing);
                    return ListView(
                      padding: EdgeInsets.all(tv ? 82 : 22),
                      children: [
                        Align(child: _tabs(context, tv)),
                        gap(28),
                        text('Reader controls', tv ? 48 : 26, bold: true),
                        gap(22),
                        Wrap(
                          spacing: 10,
                          runSpacing: 12,
                          children: [
                            action(
                              playing ? 'Pause' : 'Play',
                              playing
                                  ? Icons.pause_rounded
                                  : Icons.play_arrow_rounded,
                              toggle,
                              primary: true,
                              tv: tv,
                              first: true,
                            ),
                            action(
                              'Continue reading',
                              Icons.menu_book_rounded,
                              toggle,
                              prominent:
                                  displayOf(context).mobile &&
                                  !displayOf(context).short,
                              primary:
                                  displayOf(context).mobile &&
                                  !displayOf(context).short,
                              tv: tv,
                            ),
                            action(
                              'Reading mode',
                              Icons.text_fields,
                              () => setState(() => choosing = !choosing),
                              arrow: true,
                              tv: tv,
                            ),
                          ],
                        ),
                        if (choosing) ...[
                          gap(14),
                          ReadingModeSelector(
                            selected: mode,
                            choose: (i) => setState(() {
                              mode = i;
                              choosing = false;
                            }),
                          ),
                        ],
                        gap(36),
                        text('The River Gate', tv ? 64 : 36, book: true),
                        gap(12),
                        text(
                          'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
                          tv ? 36 : 22,
                          book: true,
                          height: 1.55,
                        ),
                        gap(20),
                        text(
                          'Chapter 1  ·  The crossing',
                          tv ? 24 : 15,
                          color: muted,
                        ),
                        gap(30),
                        Wrap(
                          spacing: 12,
                          runSpacing: 10,
                          children: [
                            for (final item in {
                              'Canvas': tones.canvas,
                              'Surface': tones.raised,
                              'Text': tones.ink,
                              'Accent': tones.accent,
                            }.entries)
                              Column(
                                children: [
                                  Container(
                                    width: 64,
                                    height: 44,
                                    decoration: pane(
                                      radius: 10,
                                      fill: item.value,
                                      line: tones.control,
                                    ),
                                  ),
                                  gap(7),
                                  text(item.key, 13),
                                ],
                              ),
                          ],
                        ),
                      ],
                    );
                  },
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

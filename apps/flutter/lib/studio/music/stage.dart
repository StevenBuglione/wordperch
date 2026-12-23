import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/components.dart';
import '../../reader/display_options.dart';
import '../../reader/focus/progress.dart';
import '../../reader/page_controls.dart';
import '../../reader/page_timeline.dart';
import '../../reader/page_underlay.dart';
import '../../reader/phone_reading_dock.dart';
import '../../ui/glass_menu.dart';
import 'art.dart';
import 'card.dart';
import 'sample.dart';

class MusicStage extends StatefulWidget {
  const MusicStage(this.page, this.state, {this.card, super.key});
  final PageControls page;
  final MusicState state;
  final MusicCard? card;

  @override
  State<MusicStage> createState() => _MusicStageState();
}

class _MusicStageState extends State<MusicStage> {
  final cover = GlobalKey(), dock = GlobalKey();
  late final reader = widget.page.r;
  bool showing = false;

  @override
  void initState() {
    super.initState();
    if (widget.card case final card?) {
      WidgetsBinding.instance.addPostFrameCallback((_) => open(card));
    }
  }

  Future<void> open([MusicCard? card]) async {
    final box = dock.currentContext!.findRenderObject()! as RenderBox;
    setState(() => showing = true);
    await showGlassPopover<void>(
      cover.currentContext!,
      dismiss: 'Close',
      origin: AlignmentDirectional.bottomCenter,
      width: cardWidth,
      fallbackAnchor: box.localToGlobal(Offset.zero) & box.size,
      builder: (_) => card ?? MusicCard(widget.state),
    );
    if (mounted) setState(() => showing = false);
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final paper = PageTone.of(reader).palette(context).background;
    final ink = pageInk(reader);
    final edge = d.w < 380 ? 12.0 : 24.0;
    final actions = <(String, IconData)>[
      ('Contents', Icons.list),
      ('X-Ray', Icons.center_focus_strong),
      ('Ask', Icons.chat_bubble_outline_rounded),
      ('Talk', Icons.graphic_eq),
      ('Display', Icons.text_fields),
    ];
    return ToneScope(
      pageControlsTone(context, paper),
      child: Material(
        type: MaterialType.transparency,
        child: Stack(
          fit: StackFit.expand,
          children: [
            Align(
              alignment: Alignment.bottomCenter,
              child: ColoredBox(
                color: paper,
                child: Padding(
                  padding: EdgeInsets.fromLTRB(edge, 0, edge, 18),
                  child: ProgressControls(
                    reader,
                    (toggle, hide) => Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Visibility.maintain(
                          visible: !showing,
                          child: PageTimeline(
                            reader,
                            foreground: ink,
                            showLabel: true,
                            toggleInfo: toggle,
                            hideInfo: hide,
                          ),
                        ),
                        ListenableBuilder(
                          listenable: widget.state,
                          builder: (context, _) => _dock(actions),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _dock(List<(String, IconData)> actions) {
    final state = widget.state;
    final music = state.on ? state.music : null;
    return Stack(
      key: dock,
      children: [
        PhoneReadingDock(
          reader: reader,
          active: 'Page',
          actions: [
            for (final (name, icon) in actions) (name, icon, (_) {}),
            if (music != null) ('Music', Icons.crop_square, (_) => open()),
          ],
          choosing: false,
          toggle: () {},
          dismiss: () {},
        ),
        if (music != null)
          PositionedDirectional(
            end: 5,
            bottom: 5,
            width: 44,
            height: 44,
            child: IgnorePointer(
              child: Center(
                child: Container(
                  key: cover,
                  foregroundDecoration: state.playing && !state.lost
                      ? null
                      : pane(radius: 7, fill: const Color(0x73000000)),
                  child: MusicCover(music, 30),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

Route<void> musicStage(MusicStage stage) => PageRouteBuilder<void>(
  opaque: false,
  transitionDuration: Duration.zero,
  reverseTransitionDuration: Duration.zero,
  pageBuilder: (_, _, _) => SafeArea(child: stage),
);

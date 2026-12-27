import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/spoken_turn.dart';
import '../i18n/language.dart';
import 'dock_line.dart';
import 'rooms.dart';

class UndoBar extends StatelessWidget {
  const UndoBar(this.rooms, {super.key});
  final ChatRooms rooms;

  @override
  Widget build(BuildContext context) {
    final shown = rooms.removed != null;
    final notice = rooms.notice;
    final w = context.words;
    return Positioned.fill(
      left: 20,
      right: 20,
      child: IgnorePointer(
        ignoring: !shown,
        child: DockTop(
          (_, top) => Padding(
            padding: EdgeInsets.only(bottom: top + 12),
            child: Align(
              alignment: Alignment.bottomCenter,
              child: AnimatedSwitcher(
                duration: motion(context, 260),
                switchInCurve: const Cubic(.3, 1.2, .4, 1),
                transitionBuilder: (child, t) => FadedGlass.over(
                  t.drive(
                    Animatable.fromCallback((at) => (at / .6).clamp(0.0, 1.0)),
                  ),
                  ScaleTransition(
                    scale: t.drive(Tween(begin: .86, end: 1)),
                    child: child,
                  ),
                ),
                child: shown
                    ? Center(
                        key: const ValueKey('undo'),
                        heightFactor: 1,
                        child: SpokenTurn(
                          2,
                          child: Semantics(
                            liveRegion: true,
                            child: GlassSurface(
                              child: Padding(
                                padding: const EdgeInsetsDirectional.only(
                                  start: 18,
                                ),
                                child: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Flexible(
                                      child: text(
                                        rooms.removed?.begun ?? false
                                            ? w.aiChatsDraftDeleted
                                            : w.aiChatsDeleted,
                                        16,
                                        weight: FontWeight.w500,
                                        lines: 1,
                                        phone: PhoneText.body,
                                      ),
                                    ),
                                    Press(
                                      w.readerUndo,
                                      rooms.undo,
                                      Padding(
                                        padding: const EdgeInsets.symmetric(
                                          horizontal: 18,
                                          vertical: 13,
                                        ),
                                        child: text(
                                          w.readerUndo,
                                          16,
                                          weight: FontWeight.w600,
                                          color: Tones.of(context).accent,
                                          phone: PhoneText.body,
                                        ),
                                      ),
                                      grow: false,
                                    ),
                                  ],
                                ),
                              ),
                            ),
                          ),
                        ),
                      )
                    : notice != null && notice.isNotEmpty
                    ? Center(
                        key: const ValueKey('problem'),
                        heightFactor: 1,
                        child: SpokenTurn(
                          2,
                          child: GlassSurface(
                            radius: 24,
                            child: Padding(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 18,
                                vertical: 13,
                              ),
                              child: text(
                                notice,
                                16,
                                align: TextAlign.center,
                                phone: PhoneText.body,
                              ),
                            ),
                          ),
                        ),
                      )
                    : const SizedBox.shrink(),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

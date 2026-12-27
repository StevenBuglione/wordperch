import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/pane_stack.dart';
import '../../ui/top_middle.dart';
import '../../ui/wp_glyph.dart';
import '../chats/arriving.dart';
import '../chats/line.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import '../wide/beside.dart';
import 'desk.dart';

class ChatHeader extends StatelessWidget {
  const ChatHeader(
    this.desk, {
    required this.models,
    this.showHistory,
    this.back,
    this.playing,
    this.closes = false,
    super.key,
  });
  final bool closes;
  final Widget? playing;
  final ChatDesk desk;
  final ValueChanged<BuildContext> models;
  final VoidCallback? showHistory, back;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final arriving = ChatArrival.of(context)?.chat;
    final title = arriving?.title ?? desk.chat.thread?['title'] as String?;
    final model = desk.chat.selected;
    final account = PhoneChrome.accountOf(context);
    final name = model?.label ?? context.words.composerPickModel;
    final beside = BesideList.of(context) != null;
    final talking = title != null && (arriving != null || !desk.empty);
    final leading = [
      if (back case final leave?)
        GlassSurface(
          child: circle(
            closes ? context.words.commonClose : context.words.composerBack,
            closes ? Icons.close : Icons.arrow_back_ios_new,
            leave,
            flat: true,
            size: 46,
          ),
        )
      else if (showHistory case final open? when !beside)
        SharedPiece(
          'chats',
          lands: true,
          child: GlassSurface(
            child: circle(
              context.words.composerHistory,
              Icons.short_text_rounded,
              open,
              flat: true,
              size: 46,
            ),
          ),
        ),
    ];
    final trailing = [
      if (playing case final now?) ...[now, if (!desk.empty) gap(8)],
      if (desk.empty && playing != null)
        const SizedBox.shrink()
      else if (desk.empty && account != null)
        account
      else if (!beside)
        GlassSurface(
          child: circle(
            context.words.composerFresh,
            Icons.edit_square,
            desk.fresh,
            flat: true,
            size: 46,
          ),
        ),
    ];
    final capsule = desk.unconnected
        ? const SizedBox.shrink()
        : _Capsule(
            desk.empty && arriving == null,
            Builder(
              builder: (button) => Press(
                '${context.words.composerPickModel}, $name',
                () => models(button),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  child: BarTitle(
                    most: talking ? 1.2 : 1.35,
                    Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        if (talking)
                          ChatTitle(
                            arriving?.id ?? desk.chat.thread!['id'] as String,
                            title,
                            lands: true,
                          ),
                        Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Flexible(
                              child: text(
                                name,
                                talking ? 13.5 : 17,
                                phone: talking ? PhoneText.note : null,
                                weight: talking
                                    ? FontWeight.w500
                                    : FontWeight.w600,
                                tracking: talking ? -.05 : -.3,
                                color: talking ? muted : white,
                                height: 1.2,
                                lines: 1,
                              ),
                            ),
                            gap(4),
                            WpGlyph(
                              Icons.expand_more,
                              size: talking ? 12 : 15,
                              color: tone.secondary,
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                ),
                grow: false,
                radius: UiCorner.group,
              ),
            ),
          );
    final middle = TopMiddle.of(context);
    return SizedBox(
      height: 48,
      child: Row(
        children: middle == 0
            ? [...leading, Expanded(child: Center(child: capsule)), ...trailing]
            : [
                Expanded(
                  child: Row(
                    children: [
                      ...leading,
                      Flexible(child: capsule),
                    ],
                  ),
                ),
                SizedBox(width: middle + 2 * TopMiddle.apart),
                Expanded(
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.end,
                    children: trailing,
                  ),
                ),
              ],
      ),
    );
  }
}

class _Capsule extends StatelessWidget {
  const _Capsule(this.bare, this.child);
  final bool bare;
  final Widget child;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 8),
    child: bare
        ? BesideGlass(child)
        : GlassSurface(child: SizedBox(height: 46, child: child)),
  );
}

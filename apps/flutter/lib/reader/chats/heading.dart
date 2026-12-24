import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';

class ChatHeading extends StatelessWidget {
  const ChatHeading(this.label, {this.open, super.key});
  final String label;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final go = open;
    if (go == null) {
      return Semantics(
        header: true,
        child: text(
          label,
          25,
          bold: true,
          tracking: -.6,
          phone: PhoneText.heading,
        ),
      );
    }
    final tone = Tones.of(context);
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: Press(
        label,
        go,
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            widthFactor: 1,
            heightFactor: 1,
            child: Semantics(
              header: true,
              child: Text.rich(
                TextSpan(
                  text: '$label\u2060',
                  children: [
                    WidgetSpan(
                      alignment: PlaceholderAlignment.middle,
                      child: Padding(
                        padding: const EdgeInsetsDirectional.only(start: 4),
                        child: WpGlyph(
                          Icons.chevron_right,
                          size: 19,
                          color: tone.secondary,
                        ),
                      ),
                    ),
                  ],
                ),
                style: type(
                  onPhone(context, 22, 25),
                  bold: true,
                  tracking: -.6,
                  color: tone.ink,
                ),
              ),
            ),
          ),
        ),
        radius: 10,
        grow: false,
      ),
    );
  }
}

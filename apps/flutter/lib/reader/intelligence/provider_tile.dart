import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../data/ai_accounts.dart';
import '../../kit.dart';

class ProviderTile extends StatelessWidget {
  const ProviderTile(this.account, {this.side = 30, super.key});
  final AiAccount account;
  final double side;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final mark =
        ProviderMark.of(account.id) ?? ProviderMark.of(account.harness);
    return ExcludeSemantics(
      child: Container(
        width: side,
        height: side,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: tone == Tones.paper
              ? const Color(0xfff1f1f4)
              : const Color(0xff3a3a3d),
          borderRadius: BorderRadius.circular(side * .26),
        ),
        child: mark == null
            ? MediaQuery.withNoTextScaling(
                child: text(account.badge, side * .4, bold: true),
              )
            : DefaultTextStyle.merge(
                style: TextStyle(color: tone.ink),
                child: mark.glyph(side * .6, tinted: true),
              ),
      ),
    );
  }
}

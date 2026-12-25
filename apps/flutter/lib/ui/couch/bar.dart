import 'package:material_ui/material_ui.dart';

import '../navigation_mark.dart';
import '../press.dart';
import '../tones.dart';
import '../typography.dart';
import 'standing.dart';

typedef CouchTab = ({
  Object id,
  String title,
  IconData? icon,
  Widget page,
  bool floats,
});

class CouchBar extends StatelessWidget {
  const CouchBar({
    required this.tabs,
    required this.chosen,
    required this.nodes,
    required this.open,
    required this.account,
    super.key,
  });
  final List<CouchTab> tabs;
  final int chosen;
  final List<FocusNode> nodes;
  final ValueChanged<int> open;
  final Widget account;

  static const height = 72.0, top = 48.0;
  static const _pad = 7.0;

  @override
  Widget build(BuildContext context) => SizedBox(
    height: height,
    child: Stack(
      clipBehavior: Clip.none,
      alignment: Alignment.center,
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 210),
          child: FittedBox(fit: BoxFit.scaleDown, child: _pill(context)),
        ),
        PositionedDirectional(end: 96, child: account),
      ],
    ),
  );

  Widget _pill(BuildContext context) {
    final tone = Tones.of(context);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: Color.alphaBlend(
          tone.ink.withValues(alpha: .1),
          tone.canvas,
        ).withValues(alpha: .86),
        borderRadius: BorderRadius.circular(height / 2),
        border: Border.all(color: tone.ink.withValues(alpha: .1)),
      ),
      child: Padding(
        padding: const EdgeInsets.all(_pad),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 4,
          children: [for (var i = 0; i < tabs.length; i++) _tab(context, i)],
        ),
      ),
    );
  }

  Widget _tab(BuildContext context, int index) {
    final (:title, :icon, id: _, page: _, floats: _) = tabs[index];
    final here = index == chosen;
    return Semantics(
      selected: here,
      child: Press(
        title,
        () => open(index),
        Builder(
          builder: (context) => Container(
            height: height - _pad * 2,
            constraints: BoxConstraints(minWidth: icon == null ? 116 : 84),
            padding: EdgeInsets.symmetric(horizontal: icon == null ? 30 : 26),
            alignment: Alignment.center,
            decoration: here && !Standing.of(context)
                ? BoxDecoration(
                    color: Tones.of(context).ink.withValues(alpha: .19),
                    borderRadius: BorderRadius.circular(height),
                  )
                : null,
            child: icon == null
                ? text(title, 28, weight: FontWeight.w500, tracking: -.3)
                : NavigationMark(icon, Tones.of(context).ink, 31),
          ),
        ),
        radius: height,
        grow: false,
        focusNode: nodes[index],
      ),
    );
  }
}

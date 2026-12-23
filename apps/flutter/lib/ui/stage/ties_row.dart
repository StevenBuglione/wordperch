import 'package:material_ui/material_ui.dart';

import '../../domain/ties.dart';
import 'edge_words.dart';
import 'look.dart';

class TieRow extends StatelessWidget {
  const TieRow({
    required this.node,
    required this.label,
    required this.focused,
    required this.on,
    required this.named,
    required this.big,
    required this.told,
    required this.touched,
    super.key,
  });
  final TieNode node;
  final String label;
  final bool focused;
  final double on, named, big, told;
  final VoidCallback touched;

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final look = scope.look;
    final name = look
        .title(Color.lerp(look.ink, look.first, big))
        .copyWith(fontSize: 27 + 5 * big, letterSpacing: -.75 - .25 * big);
    final row = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 4,
      children: [
        Opacity(
          opacity: scope.carried == node.id ? 0 : 1,
          child: named >= 1
              ? AnchorText(node.id, node.name, name)
              : Stack(
                  children: [
                    Opacity(
                      opacity: named,
                      child: Text(node.name, style: name),
                    ),
                    Positioned(
                      left: 0,
                      bottom: 5,
                      child: Opacity(
                        opacity: 1 - named,
                        child: Container(
                          width: 128,
                          height: StageLook.stroke,
                          color: look.quiet,
                        ),
                      ),
                    ),
                  ],
                ),
        ),
        AnimatedSwitcher(
          duration: scope.still ? Duration.zero : StageLook.arriving,
          layoutBuilder: (now, before) =>
              Stack(alignment: Alignment.topLeft, children: [...before, ?now]),
          child: Opacity(
            key: ValueKey(label),
            opacity: named,
            child: Text(
              label,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: look.detail(),
            ),
          ),
        ),
        if (told > 0)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Opacity(
              opacity: ((told - .3) / .7).clamp(0, 1),
              child: Text('“${node.line}”', style: look.kept()),
            ),
          ),
      ],
    );
    return Semantics(
      button: true,
      label: named < 1
          ? ''
          : '${node.name}. $label${told > 0 ? '. ${node.line}' : ''}',
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: touched,
        child: OverflowBox(
          alignment: Alignment.topLeft,
          minHeight: 0,
          maxHeight: double.infinity,
          child: Opacity(opacity: on.clamp(0, 1), child: row),
        ),
      ),
    );
  }
}

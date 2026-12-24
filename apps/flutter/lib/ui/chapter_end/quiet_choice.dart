import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../press.dart';
import '../tokens.dart';
import '../typography.dart';

class QuietChoice extends StatelessWidget {
  const QuietChoice(
    this.label,
    this.run, {
    required this.ink,
    this.chosen = false,
    this.bare = false,
    super.key,
  });
  final String label;
  final VoidCallback run;
  final Color ink;
  final bool chosen, bare;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: chosen,
    child: Press(
      label,
      run,
      feel: true,
      AnimatedContainer(
        duration: motion(context, 200),
        constraints: const BoxConstraints(minHeight: 44),
        padding: EdgeInsets.symmetric(horizontal: bare ? 0 : 18, vertical: 10),
        decoration: BoxDecoration(
          color: bare ? null : ink.withValues(alpha: chosen ? .22 : .08),
          borderRadius: BorderRadius.circular(UiCorner.group),
        ),
        child: Text(
          label,
          style: type(
            16,
            weight: bare ? FontWeight.w400 : FontWeight.w500,
            color: ink.withValues(alpha: bare ? .62 : .92),
            tracking: -.2,
            height: 1.3,
          ),
        ),
      ),
    ),
  );
}

TextStyle quietLine(Color ink, {double strength = .8}) => type(
  17,
  color: ink.withValues(alpha: strength),
  tracking: -.3,
  height: 1.36,
);

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/standing.dart';

class TvGo extends StatelessWidget {
  const TvGo(this.name, {this.run, super.key});
  final String name;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    focused: true,
    label: name,
    excludeSemantics: true,
    onTap: run,
    child: GestureDetector(
      onTap: run,
      child: Standing(
        true,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Container(
              height: 72,
              padding: const EdgeInsets.symmetric(horizontal: 40),
              decoration: CouchLook.filled(100),
              child: Center(
                widthFactor: 1,
                child: text(
                  name,
                  29,
                  weight: FontWeight.w600,
                  color: Tones.focused.ink,
                  lines: 1,
                ),
              ),
            ),
            if (FocusRing.wanted(context)) const FocusRing(100),
          ],
        ),
      ),
    ),
  );
}

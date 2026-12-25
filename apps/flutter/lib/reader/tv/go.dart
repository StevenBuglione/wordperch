import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/glass.dart';
import '../../ui/couch/standing.dart';

class TvGo extends StatelessWidget {
  const TvGo(this.name, {this.run, this.lit = true, super.key});
  final String name;
  final VoidCallback? run;
  final bool lit;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    focused: lit,
    label: name,
    excludeSemantics: true,
    onTap: run,
    child: GestureDetector(
      onTap: run,
      child: Standing(
        lit,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            if (lit)
              DecoratedBox(decoration: CouchLook.filled(100), child: _face())
            else
              CouchGlass(radius: 100, child: _face()),
            if (lit && FocusRing.wanted(context)) const FocusRing(100),
          ],
        ),
      ),
    ),
  );

  Widget _face() => SizedBox(
    height: 72,
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 40),
      child: Center(
        widthFactor: 1,
        child: text(
          name,
          29,
          weight: FontWeight.w600,
          color: lit ? Tones.focused.ink : white,
          lines: 1,
        ),
      ),
    ),
  );
}

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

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
      child: Container(
        height: 72,
        padding: const EdgeInsets.symmetric(horizontal: 40),
        decoration: const ShapeDecoration(
          shape: StadiumBorder(),
          color: Colors.white,
        ),
        child: Center(
          widthFactor: 1,
          child: text(
            name,
            29,
            weight: FontWeight.w600,
            color: Colors.black,
            lines: 1,
          ),
        ),
      ),
    ),
  );
}

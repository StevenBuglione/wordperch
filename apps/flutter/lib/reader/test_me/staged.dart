import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/catch_up/runs_on.dart';

class StagedScroll extends StatelessWidget {
  const StagedScroll(this.reading, {required this.children, super.key});
  final ScrollController reading;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) => RunsOn(
      child: SingleChildScrollView(
        controller: reading,
        child: ConstrainedBox(
          constraints: BoxConstraints(
            minHeight: room.maxHeight,
            minWidth: room.maxWidth,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisAlignment: televisionOf(context)
                ? MainAxisAlignment.center
                : MainAxisAlignment.start,
            children: children,
          ),
        ),
      ),
    ),
  );
}

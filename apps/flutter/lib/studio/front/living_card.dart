import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'books.dart';
import 'jackets.dart';
import 'pieces.dart';

class ReturnCard extends StatelessWidget {
  const ReturnCard({super.key});

  static const _words =
      'Mara has the key, and Tomas knows it. She left him at the ferry steps '
      'an hour before the tide.';

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Panel(
      name: _words,
      fill: JacketScope.tint(context, riverGate),
      padding: const EdgeInsets.all(20),
      child: SizedBox(
        width: double.infinity,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(_words, 17, height: 1.35, tracking: -.3),
            gap(16),
            const ResumeButton('Talk me back in', icon: null, height: 42),
          ],
        ),
      ),
    ),
  );
}

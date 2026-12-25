import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import 'look.dart';

class GroupPage extends StatelessWidget {
  const GroupPage(this.slivers, {super.key});
  final List<Widget> slivers;

  static const _ground = Color(0xff2c2c2e);

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Scaffold(
      backgroundColor: tones == Tones.contrast ? tones.canvas : _ground,
      body: CouchScroll(slivers),
    );
  }
}

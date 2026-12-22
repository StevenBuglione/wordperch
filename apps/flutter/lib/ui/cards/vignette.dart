import 'package:material_ui/material_ui.dart';

import '../scene/scene_view.dart';

class Vignette extends StatelessWidget {
  const Vignette(this.scene, {this.step = 0, super.key});
  final Object? scene;
  final int step;

  @override
  Widget build(BuildContext context) => SceneView(switch (scene) {
    'cliff' => 'shore',
    'boat' => 'sea',
    final other => other,
  }, step: step);
}

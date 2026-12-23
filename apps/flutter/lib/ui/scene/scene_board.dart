import 'package:material_ui/material_ui.dart';

import '../cards/models.dart';
import '../typography.dart';
import 'scene_view.dart';
import 'spec.dart';

class SceneBoard extends StatefulWidget {
  const SceneBoard({required this.scenes, super.key});
  final List<Fields> scenes;
  @override
  State<SceneBoard> createState() => _SceneBoardState();
}

class _SceneBoardState extends State<SceneBoard> {
  final steps = <int, int>{};

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return ListView.separated(
      padding: EdgeInsets.fromLTRB(16, safe.top + 58, 16, safe.bottom + 20),
      itemCount: widget.scenes.length,
      separatorBuilder: (_, _) => const SizedBox(height: 14),
      itemBuilder: (context, i) {
        final row = widget.scenes[i];
        final scene = SceneSpec.of(row['scene']);
        final step = steps[i] ?? 0;
        final said = scene.beats.elementAtOrNull(step)?.text('text');
        return Semantics(
          button: true,
          child: GestureDetector(
            onTap: () => setState(
              () => steps[i] =
                  (step + 1) % (scene.beats.isEmpty ? 1 : scene.beats.length),
            ),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(26),
              child: SizedBox(
                height: 330,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    SceneView(row['scene'], step: step),
                    Positioned(
                      left: 18,
                      right: 18,
                      bottom: 14,
                      child: Text(
                        said ?? row.text('title'),
                        style: type(16, weight: FontWeight.w600, height: 1.3)
                            .copyWith(
                              shadows: const [
                                Shadow(blurRadius: 12),
                                Shadow(blurRadius: 4),
                              ],
                            ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

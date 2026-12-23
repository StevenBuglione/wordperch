import 'package:flutter/widgets.dart';

class HeaderFade extends StatelessWidget {
  const HeaderFade(this.page, {super.key});
  final Color page;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            for (final cover in const [1.0, 1.0, .74, .3, .08, 0.0])
              page.withValues(alpha: cover),
          ],
          stops: const [0, .78, .85, .91, .96, 1],
        ),
      ),
    ),
  );
}

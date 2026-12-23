import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/shimmer.dart';
import 'cover.dart';

class _Late extends StatefulWidget {
  const _Late(this.child);
  final Widget child;

  @override
  State<_Late> createState() => _LateState();
}

class _LateState extends State<_Late> {
  bool slow = false;
  late final Timer timer;

  @override
  void initState() {
    super.initState();
    timer = Timer(
      const Duration(milliseconds: 260),
      () => setState(() => slow = true),
    );
  }

  @override
  void dispose() {
    timer.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: AnimatedOpacity(
      opacity: slow ? 1 : 0,
      duration: motion(context, 240),
      child: Shimmer(widget.child),
    ),
  );
}

Widget _bar(BuildContext context, double part, double height) =>
    FractionallySizedBox(
      alignment: AlignmentDirectional.centerStart,
      widthFactor: part,
      child: Container(
        height: height,
        decoration: pane(
          fill: Tones.of(context).ink.withValues(alpha: .1),
          radius: height / 2,
        ),
      ),
    );

class WaitingChats extends StatelessWidget {
  const WaitingChats({super.key});

  @override
  Widget build(BuildContext context) => SliverToBoxAdapter(
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 20),
      child: _Late(
        Column(
          children: [
            for (final width in const [124.0, 88.0, 88.0])
              Padding(
                padding: const EdgeInsets.only(bottom: 28),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 20,
                  children: [
                    Container(
                      width: width,
                      height: width * jacket,
                      decoration: pane(
                        fill: Tones.of(context).ink.withValues(alpha: .1),
                        radius: 6,
                      ),
                    ),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          gap(4),
                          _bar(context, .5, 11),
                          gap(14),
                          _bar(context, .92, 15),
                          gap(9),
                          _bar(context, .74, 11),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
          ],
        ),
      ),
    ),
  );
}

class WaitingWords extends StatelessWidget {
  const WaitingWords({required this.top, super.key});
  final double top;

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.topCenter,
    child: Padding(
      padding: EdgeInsets.fromLTRB(20, top + 30, 20, 0),
      child: _Late(
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          spacing: 14,
          children: [
            FractionallySizedBox(
              alignment: AlignmentDirectional.centerEnd,
              widthFactor: .62,
              child: _bar(context, 1, 42),
            ),
            gap(10),
            for (final part in const [.96, .88, .93, .52])
              _bar(context, part, 14),
          ],
        ),
      ),
    ),
  );
}

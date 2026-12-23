import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import 'copy.dart';
import 'edge_words.dart';
import 'glide.dart';
import 'look.dart';
import 'place_painter.dart';

typedef PlaceWater = ({List<Offset> path, double width});
typedef PlaceWay = ({String id, List<Offset> path, String state});
typedef PlaceSpot = ({String id, String name, Offset at, bool left});
typedef PlacePerson = ({String id, String name, String at});

class PlacePicture extends StatefulWidget {
  const PlacePicture({
    required this.waters,
    required this.ways,
    required this.spots,
    required this.people,
    required this.rise,
    required this.focus,
    this.line,
    super.key,
  });
  final List<PlaceWater> waters;
  final List<PlaceWay> ways;
  final List<PlaceSpot> spots;
  final List<PlacePerson> people;
  final double rise;
  final String? focus, line;

  @override
  State<PlacePicture> createState() => _PlacePictureState();
}

class _PlacePictureState extends State<PlacePicture>
    with TickerProviderStateMixin {
  late final glide = Glide<Object>(this);
  bool started = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (started) return;
    started = true;
    _aim(fresh: true);
  }

  @override
  void didUpdateWidget(PlacePicture old) {
    super.didUpdateWidget(old);
    _aim();
  }

  @override
  void dispose() {
    glide.dispose();
    super.dispose();
  }

  void _aim({bool fresh = false}) {
    final next = <Object, double>{'water': 1, 'rise': widget.rise};
    final entering = <Object, double>{'water': 0};
    final waits = <Object, double>{};
    for (final (i, way) in widget.ways.indexed) {
      next[(way.id, 'there')] = way.state == 'there' ? 1 : 0;
      next[(way.id, 'ghost')] = way.state == 'imagined' ? 1 : 0;
      entering[(way.id, 'there')] = 0;
      entering[(way.id, 'ghost')] = 0;
      if (fresh) waits[(way.id, 'there')] = math.min(.6, .3 + i * .1);
    }
    for (final (i, spot) in widget.spots.indexed) {
      final focused = widget.focus == null || widget.focus == spot.id;
      next[(spot.id, 'on')] = focused ? 1 : .42;
      entering[(spot.id, 'on')] = 0;
      if (fresh) waits[(spot.id, 'on')] = math.min(.7, .4 + i * .1);
    }
    for (final person in widget.people) {
      final spot = widget.spots.where((s) => s.id == person.at).firstOrNull;
      if (spot == null) continue;
      next[(person.id, 'x')] = spot.at.dx;
      next[(person.id, 'y')] = spot.at.dy;
      next[(person.id, 'on')] = 1;
      entering[(person.id, 'on')] = 0;
    }
    glide.move(
      next,
      entering: entering,
      waits: waits,
      still: StageScope.of(context).still,
      time: Duration(milliseconds: fresh ? 1700 : 1300),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final scaler = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.4);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.line case final line?) KeptLine(line),
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) {
              final chart = PlaceChart(box.biggest);
              return Stack(
                clipBehavior: Clip.none,
                fit: StackFit.expand,
                children: [
                  RepaintBoundary(
                    child: CustomPaint(
                      painter: PlacePainter(
                        chart: chart,
                        waters: widget.waters,
                        ways: widget.ways,
                        spots: widget.spots,
                        people: widget.people,
                        glide: glide,
                        look: scope.look,
                        scaler: scaler,
                      ),
                    ),
                  ),
                  for (final spot in widget.spots)
                    Positioned(
                      left: chart.on(spot.at).dx - (spot.left ? 130 : 24),
                      top: chart.on(spot.at).dy - 24,
                      width: 154,
                      height: 48,
                      child: Semantics(
                        button: true,
                        label: spot.name,
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: () {
                            Haptics.select();
                            scope.touch(
                              spot.id,
                              null,
                              StageCopy.what(spot.name),
                            );
                          },
                        ),
                      ),
                    ),
                ],
              );
            },
          ),
        ),
      ],
    );
  }
}

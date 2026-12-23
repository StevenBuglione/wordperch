import 'package:flutter/widgets.dart';

import '../../ui/cover_tint.dart';
import 'talk.dart';

typedef LiveRoom = ({
  double top,
  double bottom,
  double shown,
  CoverTint tint,
  ImageProvider? cover,
});

typedef LiveStageSlot =
    Widget Function(BuildContext context, LiveTalk talk, LiveRoom room);
typedef LivePresenceSlot = Widget Function(BuildContext context, LiveTalk talk);

class LiveSlots {
  const LiveSlots({this.stage, this.presence});
  final LiveStageSlot? stage;
  final LivePresenceSlot? presence;
}

import '../../../domain/stage_event.dart';

abstract interface class StageFeed {
  Stream<StageEvent> get events;
  StagePoint get heard;
  bool get canInterrupt;
  void touched(StageTouch touch);
}

abstract interface class PageOpening {
  double get clock;
  Future<void> get gone;
  bool tries(String step);
  void warmed(String step, int milliseconds);
  Future<void> finish({required bool whole});
}

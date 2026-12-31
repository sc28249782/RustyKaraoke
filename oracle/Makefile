HK := ../../handykaraoke-original
BASSINC := $(HK)/BASS/bass24-linux
CXXFLAGS := -std=c++17 -fPIC -O2 -ffp-contract=off \
            -I$(HK) -I$(HK)/Midi -I$(BASSINC) \
            $(shell pkg-config --cflags Qt5Core)
LDLIBS := $(shell pkg-config --libs Qt5Core)

midi_harness: midi_harness.cpp $(HK)/Midi/MidiFile.cpp $(HK)/Midi/MidiEvent.cpp $(HK)/Midi/MidiHelper.cpp $(HK)/Midi/MidiHelper.h
	$(CXX) $(CXXFLAGS) midi_harness.cpp $(HK)/Midi/MidiFile.cpp $(HK)/Midi/MidiEvent.cpp $(HK)/Midi/MidiHelper.cpp -o $@ $(LDLIBS)

.PHONY: clean
clean:
	rm -f midi_harness

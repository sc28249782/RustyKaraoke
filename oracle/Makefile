HK := ../../handykaraoke-original
BASSINC := $(HK)/BASS/bass24-linux
MIDISRC := $(HK)/Midi/MidiFile.cpp $(HK)/Midi/MidiEvent.cpp $(HK)/Midi/MidiHelper.cpp
QT5 := Qt5Core Qt5Sql Qt5Widgets
CXXFLAGS := -std=c++17 -fPIC -O2 -ffp-contract=off \
            -I$(HK) -I$(HK)/Midi -I$(BASSINC) -I$(HK)/BASS/bassmidi24-linux -I$(HK)/BASS/bassmix24-linux -I$(HK)/BASS/bass_fx24-linux \
            $(shell pkg-config --cflags Qt5Core)
LDLIBS := $(shell pkg-config --libs Qt5Core)
SONGFLAGS := -std=c++17 -fPIC -O2 -ffp-contract=off \
            -I$(HK) -I$(HK)/Midi -I$(BASSINC) -I$(HK)/BASS/bassmidi24-linux -I$(HK)/BASS/bassmix24-linux -I$(HK)/BASS/bass_fx24-linux \
            $(shell pkg-config --cflags $(QT5))
SONGLIBS := $(shell pkg-config --libs $(QT5))

midi_harness: midi_harness.cpp $(HK)/Midi/MidiFile.cpp $(HK)/Midi/MidiEvent.cpp $(HK)/Midi/MidiHelper.cpp $(HK)/Midi/MidiHelper.h
	$(CXX) $(CXXFLAGS) midi_harness.cpp $(HK)/Midi/MidiFile.cpp $(HK)/Midi/MidiEvent.cpp $(HK)/Midi/MidiHelper.cpp -o $@ $(LDLIBS)

# Q_OBJECT classes need moc-generated metaobjects to link.
MOCFLAGS := -I$(HK) -I$(HK)/Midi -I$(BASSINC) -I$(HK)/BASS/bassmidi24-linux -I$(HK)/BASS/bassmix24-linux -I$(HK)/BASS/bass_fx24-linux $(shell pkg-config --cflags Qt5Core Qt5Sql Qt5Widgets)

moc_Song.cpp: $(HK)/Song.h
	moc $(MOCFLAGS) $(HK)/Song.h -o $@

moc_SongDatabase.cpp: $(HK)/SongDatabase.h
	moc $(MOCFLAGS) $(HK)/SongDatabase.h -o $@

song_harness: song_harness.cpp $(HK)/Utils.cpp $(HK)/Song.cpp $(HK)/SongDatabase.cpp $(HK)/Config.cpp $(MIDISRC) moc_Song.cpp moc_SongDatabase.cpp
	$(CXX) $(SONGFLAGS) song_harness.cpp $(HK)/Utils.cpp $(HK)/Song.cpp $(HK)/SongDatabase.cpp $(HK)/Config.cpp $(MIDISRC) moc_Song.cpp moc_SongDatabase.cpp -o $@ $(SONGLIBS)

.PHONY: clean
clean:
	rm -f midi_harness song_harness moc_Song.cpp moc_SongDatabase.cpp

package com.rijhan.deck.ui.pages.media

import com.rijhan.deck.proto.MediaAction
import com.rijhan.deck.proto.MediaPlayer
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.PlaybackState
import com.rijhan.deck.proto.RepeatMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MediaFormatTest {
    private fun snapshot(
        available: Boolean = true,
        players: Int = 1,
        state: PlaybackState = PlaybackState.PLAYBACK_STATE_PLAYING,
    ): MediaSnapshot {
        val builder = MediaSnapshot.newBuilder()
            .setAvailable(available)
            .setState(state)
        repeat(players) { index ->
            builder.addPlayers(
                MediaPlayer.newBuilder()
                    .setId("p$index")
                    .setName("Player $index")
                    .setState(state)
                    .build(),
            )
        }
        return builder.build()
    }

    // ---- Time text ----

    @Test
    fun formatsMinutesAndSeconds() {
        assertEquals("0:00", formatMediaTime(0))
        assertEquals("0:59", formatMediaTime(59_999))
        assertEquals("3:07", formatMediaTime(187_000))
    }

    @Test
    fun formatsHoursOnceAnHourHasPassed() {
        assertEquals("1:00:00", formatMediaTime(3_600_000))
        assertEquals("1:02:03", formatMediaTime(3_723_000))
    }

    @Test
    fun negativeTimeReadsAsZero() {
        assertEquals("0:00", formatMediaTime(-5_000))
    }

    @Test
    fun unknownDurationIsLive() {
        assertEquals("Live", mediaTotalLabel(0))
        assertEquals("3:07", mediaTotalLabel(187_000))
    }

    // ---- Position extrapolation ----

    @Test
    fun pausedPositionDoesNotMove() {
        assertEquals(5_000L, mediaPositionMs(5_000, playing = false, durationMs = 200_000, receivedAtMs = 1_000, nowMs = 9_000))
    }

    @Test
    fun playingPositionAddsTimeSinceTheSnapshotArrived() {
        assertEquals(6_500L, mediaPositionMs(5_000, playing = true, durationMs = 200_000, receivedAtMs = 1_000, nowMs = 2_500))
    }

    @Test
    fun extrapolationIsCappedAtTheDuration() {
        assertEquals(200_000L, mediaPositionMs(199_000, playing = true, durationMs = 200_000, receivedAtMs = 0, nowMs = 5_000))
    }

    @Test
    fun liveStreamIsNotCapped() {
        assertEquals(6_000L, mediaPositionMs(1_000, playing = true, durationMs = 0, receivedAtMs = 0, nowMs = 5_000))
    }

    @Test
    fun clockGoingBackwardsNeverRewindsThePosition() {
        assertEquals(1_000L, mediaPositionMs(1_000, playing = true, durationMs = 200_000, receivedAtMs = 5_000, nowMs = 4_000))
    }

    @Test
    fun negativePositionReadsAsZero() {
        assertEquals(0L, mediaPositionMs(-10, playing = false, durationMs = 200_000, receivedAtMs = 0, nowMs = 0))
    }

    // ---- Seek bar math ----

    @Test
    fun seekFractionFollowsThePositionAndClamps() {
        assertEquals(0.25f, seekFraction(50_000, 200_000), 0.0001f)
        assertEquals(0f, seekFraction(0, 200_000), 0.0001f)
        assertEquals(1f, seekFraction(300_000, 200_000), 0.0001f)
    }

    @Test
    fun seekFractionIsZeroForUnknownDuration() {
        assertEquals(0f, seekFraction(50_000, 0), 0.0001f)
    }

    @Test
    fun seekPositionForFractionClampsToTheTrack() {
        assertEquals(100_000L, seekPositionFor(0.5f, 200_000))
        assertEquals(0L, seekPositionFor(-1f, 200_000))
        assertEquals(200_000L, seekPositionFor(2f, 200_000))
        assertEquals(0L, seekPositionFor(Float.NaN, 200_000))
        assertEquals(0L, seekPositionFor(0.5f, 0))
    }

    @Test
    fun sliderFractionUsesTheTouchX() {
        assertEquals(0.25f, sliderFractionAt(50f, 200), 0.0001f)
        assertEquals(0f, sliderFractionAt(-20f, 200), 0.0001f)
        assertEquals(1f, sliderFractionAt(260f, 200), 0.0001f)
        assertEquals(0f, sliderFractionAt(10f, 0), 0.0001f)
    }

    // ---- Repeat and volume ----

    @Test
    fun repeatCyclesOffAllTrackOff() {
        assertEquals(RepeatMode.REPEAT_MODE_ALL, nextRepeatMode(RepeatMode.REPEAT_MODE_OFF))
        assertEquals(RepeatMode.REPEAT_MODE_TRACK, nextRepeatMode(RepeatMode.REPEAT_MODE_ALL))
        assertEquals(RepeatMode.REPEAT_MODE_OFF, nextRepeatMode(RepeatMode.REPEAT_MODE_TRACK))
    }

    @Test
    fun unspecifiedRepeatStartsTheCycleAtAll() {
        assertEquals(RepeatMode.REPEAT_MODE_ALL, nextRepeatMode(RepeatMode.REPEAT_MODE_UNSPECIFIED))
    }

    @Test
    fun volumeShowsAsAWholePercent() {
        assertEquals("42%", formatVolumePercent(0.42))
        assertEquals("0%", formatVolumePercent(0.0))
        assertEquals("100%", formatVolumePercent(1.0))
        assertEquals("100%", formatVolumePercent(1.7))
        assertEquals("0%", formatVolumePercent(Double.NaN))
    }

    @Test
    fun volumeDragSendsAtMostOncePerInterval() {
        val throttle = VolumeDragThrottle(intervalMs = 80)
        assertEquals(0.1, throttle.onDrag(0.1, 1_000)!!, 0.0001)
        assertNull(throttle.onDrag(0.2, 1_050))
        assertEquals(0.3, throttle.onDrag(0.3, 1_080)!!, 0.0001)
    }

    @Test
    fun volumeReleaseAlwaysSendsTheFinalValueAndRestartsTheThrottle() {
        val throttle = VolumeDragThrottle(intervalMs = 80)
        throttle.onDrag(0.1, 1_000)
        assertEquals(0.4, throttle.onRelease(0.4), 0.0001)
        // The next drag starts fresh, so its first value is sent at once.
        assertEquals(0.5, throttle.onDrag(0.5, 1_010)!!, 0.0001)
    }

    // ---- Artwork sampling ----

    @Test
    fun artworkIsSampledToAtMostTheLimit() {
        assertEquals(2, artworkSampleSize(1_024, 1_024, 512))
        assertEquals(4, artworkSampleSize(1_920, 1_080, 512))
        assertEquals(1, artworkSampleSize(400, 300, 512))
        assertEquals(1, artworkSampleSize(512, 512, 512))
        assertEquals(2, artworkSampleSize(513, 10, 512))
    }

    @Test
    fun unknownArtworkSizeDecodesAtFullSize() {
        assertEquals(1, artworkSampleSize(0, 0, 512))
        assertEquals(1, artworkSampleSize(2_000, 10, 0))
    }

    // ---- Screen state ----

    @Test
    fun noSnapshotIsLoading() {
        assertEquals(MediaScreen.Loading, mediaScreenFor(null))
    }

    @Test
    fun unavailableShowsTheHostReason() {
        val media = MediaSnapshot.newBuilder()
            .setAvailable(false)
            .setUnavailableReason("Media control is not set up on this PC yet.")
            .build()
        assertEquals(
            MediaScreen.Unavailable("Media control is not set up on this PC yet."),
            mediaScreenFor(media),
        )
    }

    @Test
    fun unavailableWithoutAReasonGetsAFixedLine() {
        val screen = mediaScreenFor(snapshot(available = false))
        assertEquals(MediaScreen.Unavailable(MEDIA_UNAVAILABLE_DEFAULT), screen)
    }

    @Test
    fun noPlayerIsNothingPlaying() {
        assertEquals(MediaScreen.NothingPlaying, mediaScreenFor(snapshot(players = 0)))
    }

    @Test
    fun aPlayerIsATrackEvenWhenStopped() {
        assertEquals(MediaScreen.Track, mediaScreenFor(snapshot(players = 1)))
        assertEquals(
            MediaScreen.Track,
            mediaScreenFor(snapshot(players = 1, state = PlaybackState.PLAYBACK_STATE_STOPPED)),
        )
    }

    @Test
    fun missingTitleFallsBack() {
        assertEquals(MEDIA_UNKNOWN_TITLE, mediaTitleText(""))
        assertEquals(MEDIA_UNKNOWN_TITLE, mediaTitleText("   "))
        assertEquals("Song", mediaTitleText("Song"))
    }

    @Test
    fun playingIsReadFromTheSnapshotState() {
        assertTrue(isPlaying(snapshot(state = PlaybackState.PLAYBACK_STATE_PLAYING)))
        assertFalse(isPlaying(snapshot(state = PlaybackState.PLAYBACK_STATE_PAUSED)))
        assertFalse(isPlaying(null))
    }

    // ---- Control requests ----

    @Test
    fun seekByCarriesASignedOffset() {
        val back = mediaSeekByRequest(-MEDIA_SKIP_MS)
        assertEquals(MediaAction.MEDIA_ACTION_SEEK_BY, back.action)
        assertEquals(-10_000L, back.seekOffsetMs)
    }

    @Test
    fun seekToAcceptsZero() {
        val request = mediaSeekToRequest(0)
        assertEquals(MediaAction.MEDIA_ACTION_SEEK_TO, request.action)
        assertEquals(0L, request.positionMs)
    }

    @Test
    fun toggleAndValueRequestsSetTheirFields() {
        assertEquals(MediaAction.MEDIA_ACTION_SET_SHUFFLE, mediaShuffleRequest(true).action)
        assertTrue(mediaShuffleRequest(true).flag)
        assertEquals(RepeatMode.REPEAT_MODE_TRACK, mediaRepeatRequest(RepeatMode.REPEAT_MODE_TRACK).repeat)
        assertEquals(MediaAction.MEDIA_ACTION_SET_VOLUME, mediaVolumeRequest(0.5).action)
        assertEquals(0.5, mediaVolumeRequest(0.5).volume, 0.0001)
        assertEquals(MediaAction.MEDIA_ACTION_SET_MUTE, mediaMuteRequest(true).action)
        assertTrue(mediaMuteRequest(true).flag)
    }

    @Test
    fun selectPlayerCarriesTheChosenId() {
        val request = mediaSelectPlayerRequest("browser")
        assertEquals(MediaAction.MEDIA_ACTION_SELECT_PLAYER, request.action)
        assertEquals("browser", request.playerId)
    }

    @Test
    fun plainActionsLeaveThePlayerForTheControllerToFill() {
        val request = mediaActionRequest(MediaAction.MEDIA_ACTION_PLAY)
        assertEquals(MediaAction.MEDIA_ACTION_PLAY, request.action)
        assertEquals("", request.playerId)
    }

    @Test
    fun volumeKeyEventIsAKeyChordWithoutModifiers() {
        val event = mediaKeyEvent("volume_up")
        assertEquals("volume_up", event.keyChord.key)
        assertEquals(0, event.keyChord.modifiersCount)
    }

    // ---- Why a control is unavailable ----

    @Test
    fun usableControlHasNoReason() {
        assertNull(mediaUnavailableReason(ready = true, supported = true, unsupportedText = "No next track"))
    }

    @Test
    fun notReadyWinsOverUnsupported() {
        assertEquals(
            MEDIA_WAITING_REASON,
            mediaUnavailableReason(ready = false, supported = false, unsupportedText = "No next track"),
        )
    }

    @Test
    fun unsupportedControlReadsItsOwnReason() {
        assertEquals(
            "No next track",
            mediaUnavailableReason(ready = true, supported = false, unsupportedText = "No next track"),
        )
    }

    // ---- Slider value bubble ----

    @Test
    fun bubbleCentresOnTheFractionInsideTheTrack() {
        assertEquals(50f, sliderBubbleStart(fraction = 0.5f, trackWidth = 200f, bubbleWidth = 100f), 0.01f)
    }

    @Test
    fun bubbleStaysInsideTheTrackAtBothEnds() {
        assertEquals(0f, sliderBubbleStart(fraction = 0f, trackWidth = 200f, bubbleWidth = 100f), 0.01f)
        assertEquals(100f, sliderBubbleStart(fraction = 1f, trackWidth = 200f, bubbleWidth = 100f), 0.01f)
    }

    @Test
    fun bubbleWiderThanTheTrackSitsAtZero() {
        assertEquals(0f, sliderBubbleStart(fraction = 0.9f, trackWidth = 80f, bubbleWidth = 100f), 0.01f)
    }

    @Test
    fun bubbleIgnoresANonFiniteFraction() {
        assertEquals(0f, sliderBubbleStart(fraction = Float.NaN, trackWidth = 200f, bubbleWidth = 100f), 0.01f)
    }
}

<script>
	let room;
	let inputRoom;
	let createRoomFailed = false;
	let currentWord;
	let socket;
	let paths = [[]];
	let roomNotFound = false;

	const ROOM_STORAGE_KEY = 'pictionary:room';

	// localStorage can throw (private mode, disabled storage); treat that as "nothing stored"
	function readStoredRoom() {
		try {
			return localStorage.getItem(ROOM_STORAGE_KEY) || undefined;
		} catch (e) {
			return undefined;
		}
	}
	function storeRoom(code) {
		try {
			localStorage.setItem(ROOM_STORAGE_KEY, code);
		} catch (e) {}
	}
	function clearStoredRoom() {
		try {
			localStorage.removeItem(ROOM_STORAGE_KEY);
		} catch (e) {}
	}
	function closePath() {
		paths = [...paths, []];
	}
	function pointCreated(point) {
		paths = [...paths.slice(0, paths.length - 1), [...paths[paths.length - 1], point]];
	}

	function handleAction(action) {
		switch (action.type) {
			case 'pathClosed':
				closePath();
				return;
			case 'pointCreated':
				pointCreated(action.payload);
				return;
			case 'pathSet':
				paths = action.payload;
				return;
			case 'skipWordCompleted':
				paths = [[]];
				currentWord = action.payload;
				return;
			case 'newWord':
				paths = [[]];
				currentWord = action.payload;
				return;
			case 'roomCreated':
				room = action.payload;
				storeRoom(action.payload);
				return;
			case 'RoomNotFound':
				roomNotFound = true;
				// The stored room no longer exists, so don't try to rejoin it again
				clearStoredRoom();
				return;
			case 'nextRound':
				currentWord = undefined;
				return;
			case 'clearPaths':
				paths = [[]];
				return;
		}
	}

	function socketError(e) {
		console.log("socket error:", e);
	}

	function socketClose() {
		console.log("socket closed");
		isSocketOpen = false;
		room = undefined;
		paths = [[]];
	}

	let isSocketOpen = false;
	function socketOpen() {
		console.log('socket open');
		isSocketOpen = true;
	}

	function sendIfOpen(event) {
		if (!isSocketOpen) {
			return;
		}

		const action = event.payload ? { [event.type]: event.payload } : event.type;
		socket.send(JSON.stringify(action));
	}

	function joinInputRoom() {
		joinRoom(inputRoom.trim().toLowerCase());
	}

	function socketMessage(event) {
		const actions = JSON.parse(event.data);
		typeof actions === "string"
			? handleAction({ type: actions })
			: Object.entries(actions).map(entry => handleAction({ type: entry[0], payload: entry[1] }));
	}

	const location = window.location;
	// const location = { protocol: 'https:', host: 'pictionary.motingo.com', port: '3000' };

	// Connects to an existing room, or creates a new one when roomToJoin is
	// undefined (the server sends a roomCreated message with the new code).
	function connect(roomToJoin) {
			roomNotFound = false;
			createRoomFailed = false;
			const path = roomToJoin ? `${roomToJoin}/ws` : 'ws';
			socket = new WebSocket(`${location.protocol === "http:" ? "ws" : "wss"}://${location.host}/api/v1/rooms/${path}`);
			socket.onerror = socketError;
			socket.onclose = () => {
				// Closed before the server ever told us the room code
				if (!roomToJoin && !room) {
					createRoomFailed = true;
				}
				socketClose();
			};
			socket.onopen = () => {
				if (roomToJoin) {
					room = roomToJoin;
					storeRoom(roomToJoin);
				}
				inputRoom = '';
				socketOpen();
			};
			socket.onmessage = socketMessage;
	}

	function joinRoom(roomToJoin) {
		connect(roomToJoin);
	}

	function createRoom() {
		connect(undefined);
	}

	// Closing the socket makes the server remove us from the room
	function leaveRoom() {
		clearStoredRoom();
		if (socket) {
			socket.close();
		}
	}

	// Auto-rejoin the room from before a page refresh, if there was one
	const storedRoom = readStoredRoom();
	if (storedRoom) {
		joinRoom(storedRoom);
	}

	// The board is a fixed logical canvas; the SVG viewBox scales it to whatever
	// space is available, and (on touch devices in landscape) rotates it.
	const BOARD_WIDTH = 320;
	const BOARD_HEIGHT = 640;

	// Rotation only applies to touch devices in landscape. The picture stays
	// "glued" to the device: its top points at the device's original top edge.
	let landscapeTouch = false;
	let screenAngle = 0;
	function updateOrientation() {
		landscapeTouch = orientationQuery.matches;
		const angle = screen.orientation ? screen.orientation.angle : (window.orientation || 0);
		screenAngle = ((angle % 360) + 360) % 360;
	}
	const orientationQuery = window.matchMedia('(orientation: landscape) and (pointer: coarse)');
	orientationQuery.addEventListener('change', updateOrientation);
	window.addEventListener('orientationchange', updateOrientation);
	window.addEventListener('resize', updateOrientation);
	if (screen.orientation) {
		screen.orientation.addEventListener('change', updateOrientation);
	}
	updateOrientation();

	$: rotation = !landscapeTouch ? 0 : screenAngle === 270 ? 90 : -90;
	$: viewWidth = rotation ? BOARD_HEIGHT : BOARD_WIDTH;
	$: viewHeight = rotation ? BOARD_WIDTH : BOARD_HEIGHT;
	// Maps logical board coordinates to the displayed (rotated) coordinates
	$: boardTransform =
		rotation === -90 ? `translate(0 ${BOARD_WIDTH}) rotate(-90)`
		: rotation === 90 ? `translate(${BOARD_HEIGHT} 0) rotate(90)`
		: undefined;

	let boardContent;
	let isDrawing = false;

	// Converts a pointer event to logical board coordinates, accounting for any
	// scaling or rotation via the SVG's own transform.
	function boardPoint(e) {
		const matrix = boardContent.getScreenCTM();
		if (!matrix) {
			return undefined;
		}
		const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse());
		return { x: p.x, y: p.y };
	}
	function clampPoint(p) {
		return {
			x: Math.min(BOARD_WIDTH, Math.max(0, Math.round(p.x))),
			y: Math.min(BOARD_HEIGHT, Math.max(0, Math.round(p.y)))
		};
	}
	function addPoint(e) {
		const raw = boardPoint(e);
		if (!raw) {
			return;
		}
		const action = { type: 'pointCreated', payload: clampPoint(raw) };
		handleAction(action);
		sendIfOpen(action);
	}
	function boardPointerDown(e) {
		if (!currentWord || !e.isPrimary) {
			return;
		}
		const raw = boardPoint(e);
		// Ignore presses in the letterbox area outside the canvas
		if (!raw || raw.x < 0 || raw.y < 0 || raw.x > BOARD_WIDTH || raw.y > BOARD_HEIGHT) {
			return;
		}
		e.preventDefault();
		e.currentTarget.setPointerCapture(e.pointerId);
		isDrawing = true;
		addPoint(e);
	}
	function boardPointerMove(e) {
		if (!isDrawing || !e.isPrimary) {
			return;
		}
		e.preventDefault();
		addPoint(e);
	}
	function boardPointerUp(e) {
		if (!isDrawing || !e.isPrimary) {
			return;
		}
		e.preventDefault();
		isDrawing = false;
		const action = { type: 'pathClosed' };
		handleAction(action);
		sendIfOpen(action);
	}

	function skipWord() {
		sendIfOpen({ type: 'skipWordStart' });
	}

	function nextRound() {
		handleAction({ type: 'nextRound' });
		sendIfOpen({ type: 'nextRound' });
	}

	function clearBoard() {
		handleAction({ type: 'clearPaths' });
		sendIfOpen({ type: 'clearPaths' });
	}
</script>

<main class:in-room={room}>
	{#if room}
		<header class="toolbar">
			<div class="row space-between">
				<p class="room-info">ROOM <span class="room">{room}</span></p>
				<button on:click={leaveRoom}>Leave Room</button>
			</div>
			{#if currentWord}
				<p class="word-info">Your turn! The word is<br/>
				<span class="current-word">{currentWord}</span></p>
				<div class="row actions">
					<button on:click={skipWord}>Skip Word</button>
					<button on:click={nextRound}>Next Round</button>
					<button on:click={clearBoard}>Clear</button>
				</div>
			{/if}
		</header>
		<div class="stage">
			<svg class="board" viewBox={`0 0 ${viewWidth} ${viewHeight}`} xmlns="http://www.w3.org/2000/svg"
				on:pointerdown={boardPointerDown}
				on:pointermove={boardPointerMove}
				on:pointerup={boardPointerUp}
				on:pointercancel={boardPointerUp}
				>
				<g bind:this={boardContent} transform={boardTransform}>
					<rect width={BOARD_WIDTH} height={BOARD_HEIGHT} fill="white" stroke="black" stroke-width="2" vector-effect="non-scaling-stroke"/>
					{#each paths as path}
						{#each path as point, index}
							{#if index !== 0}
								<path d={`M ${path[index - 1].x} ${path[index - 1].y} L ${point.x} ${point.y} Z`} stroke="black" stroke-width="4"/>
							{/if}
							<circle cx={point.x} cy={point.y} r="2" fill="black"/>
						{/each}
					{/each}
				</g>
			</svg>
		</div>
	{:else}
		<div class="lobby">
			<h1>Pictionary</h1>
			{#if createRoomFailed}
			<p class="error">Uh-oh, something went wrong creating a new game, please try again!</p>
			{/if}
			<button on:click={createRoom}>
				Create a Game
			</button>
			<p>or</p>
			<input bind:value={inputRoom} autocapitalize="off" autocorrect="off" autocomplete="off" spellcheck="false" />
			<button on:click={joinInputRoom}>
				Join a Game
			</button>
			{#if roomNotFound}
			<p class="error">Uh-oh, I couldn't find that room. Please try again!</p>
			{/if}
		</div>
	{/if}
</main>

<style>
	main {
		--color-red: #ff3e00;

		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		width: 100%;
		height: 100dvh;
		padding: max(8px, env(safe-area-inset-top)) max(8px, env(safe-area-inset-right))
			max(8px, env(safe-area-inset-bottom)) max(8px, env(safe-area-inset-left));
		gap: 8px;
		overflow: hidden;
		text-align: center;
	}

	h1 {
		color: var(--color-red);
		text-transform: uppercase;
		font-size: 2em;
		font-weight: 100;
		margin: 0px 0px 0.2em 0px;
	}

	p {
		margin: 0px;
	}

	button {
		padding: 0.5em 0.9em;
		font-size: 0.9rem;
	}

	.lobby {
		margin: auto;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.7em;
	}

	.lobby input {
		font-size: 16px; /* avoids iOS zoom-on-focus */
	}

	.toolbar {
		flex: 0 0 auto;
		width: 100%;
		max-width: 28rem;
		margin: 0 auto;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.room-info {
		line-height: 1;
	}

	.word-info {
		line-height: 1.1;
	}

	.current-word {
		font-size: clamp(1.4rem, 7vw, 2.4rem);
		line-height: 1.2;
	}

	/* The stage takes all the space left over; the SVG viewBox letterboxes the board into it */
	.stage {
		flex: 1 1 0;
		min-width: 0;
		min-height: 0;
	}

	.board {
		display: block;
		width: 100%;
		height: 100%;
		touch-action: none;
		user-select: none;
		-webkit-user-select: none;
		-webkit-touch-callout: none;
	}

	.room {
		text-transform: uppercase;
		font-weight: 600;
	}

	.error {
		color: var(--color-red);
	}

	.row {
		display: flex;
		flex-direction: row;
		align-items: center;
		gap: 6px;
	}

	.actions button {
		flex: 1 1 0;
	}

	.space-between { justify-content: space-between; }

	/* Touch devices in landscape: toolbar becomes a side column and the board
	   (rotated in script) fills the rest. Desktop always stays portrait. */
	@media (orientation: landscape) and (pointer: coarse) {
		main.in-room {
			flex-direction: row;
		}
		.toolbar {
			flex: 0 0 min(14rem, 32vw);
			max-width: none;
			margin: 0;
			overflow-y: auto;
		}
		.toolbar .row {
			flex-direction: column;
			align-items: stretch;
		}
	}
</style>

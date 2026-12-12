const list = document.querySelector("#messages")
const input = document.querySelector("#text")
const show = (text) => list.appendChild(Object.assign(document.createElement("li"), { textContent: text }))

const ws = new WebSocket(`ws://${location.host}/rooms/lobby`)
ws.onopen = () => console.log("connected")
ws.onmessage = (event) => show(event.data)

document.querySelector("#form").onsubmit = (event) => {
  event.preventDefault()
  ws.send(input.value)
  show(`me: ${input.value}`)
  input.value = ""
}

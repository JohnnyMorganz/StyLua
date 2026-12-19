while   local   line   =   reader:nextLine()   do
process(line)
end

while const item = queue:pop() do print(item) end

while local x : number? = getValue() do
	print(x)
end

while   const   name : string?   =   getName()   do
	print(name)
end

while local value = (getNext()) do
	print(value)
end

while local someLongBindingName = resolveSomethingWithAVeryLongFunctionName(argumentNumberOne, argumentNumberTwo, argumentNumberThree) do
	print(someLongBindingName)
end

while local someLongBindingName: SomeVeryLongTypeName = resolveSomethingWithLongName(argumentOne) and fallbackValueForBinding do
	print(someLongBindingName)
end

while local nextNode = getNodeWithAVeryLongFunctionName(currentNodeIdentifier) or getFallbackNodeForTheTraversalOfTheGraph(rootNode) do
	print(nextNode)
end

local function drain(queue)
	while local item = queue:pop() do
		while const child = item:nextChildWithAVeryLongMethodName(childFilterPredicate) or item:fallbackChild(defaultChildValue) do
			print(child)
		end
	end
end

local const = true
while const do
	const = false
end
